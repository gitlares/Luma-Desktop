//! Compositor decorations. Client pixels remain untouched.
use super::*;
use smithay::{
    backend::renderer::{
        Frame, Renderer,
        element::{Element, Id, RenderElement},
        gles::{GlesPixelProgram, GlesTexProgram, Uniform, UniformName, UniformType},
        utils::CommitCounter,
    },
    utils::Physical,
};
use std::collections::HashMap;

use crate::mode::Mode;
#[derive(Default)]
pub(super) struct Effects {
    shadow: Option<GlesPixelProgram>,
    glass: Option<GlesTexProgram>,
    windows: HashMap<Id, (bool, PixelShaderElement)>,
    dock: Lens,
    sidebars: [Lens; 4],
}

impl Effects {
    pub fn prepare(&mut self, renderer: &mut GlesRenderer, mode: Mode) -> Result<()> {
        if mode.shadows && self.shadow.is_none() {
            self.shadow =
                Some(renderer.compile_custom_pixel_shader(include_str!("shadow.frag"), &[])?);
        }
        if mode.glass && self.glass.is_none() {
            self.glass = Some(renderer.compile_custom_texture_shader(
                include_str!("glass.frag"),
                &[
                    UniformName::new("extent", UniformType::_2f),
                    UniformName::new("inset", UniformType::_2f),
                    UniformName::new("radius", UniformType::_1f),
                    UniformName::new("sidebar", UniformType::_1f),
                ],
            )?);
        }
        if !mode.glass {
            self.dock = Lens::default();
            self.sidebars = Default::default();
        }
        if !mode.shadows {
            self.windows.clear();
        }
        Ok(())
    }

    pub fn decorate<'a>(
        &'a mut self,
        app: &mut App,
        view: &heads::View,
        scene: &mut Vec<Draw<'a>>,
    ) -> Result<()> {
        let scale = view.scale.into();
        // A sliding desktop brings the windows of its neighbor with it.
        let windows: Vec<Window> = app
            .current
            .space
            .elements()
            .chain(app.incoming().into_iter().flat_map(|ws| ws.space.elements()))
            .cloned()
            .collect();
        if app.effects.shadows {
            let program = self.shadow.as_ref().unwrap();
            self.windows
                .retain(|id, _| scene.iter().any(|e| e.id() == id));
            let front = app.front();
            for w in &windows {
                let id = Id::from_wayland_resource(top(w).wl_surface());
                let Some(i) = scene.iter().position(|e| e.id() == &id) else {
                    continue;
                };
                // Foreign clients may already paint their own shadows or have arbitrary shapes.
                let field = match app_id(w).as_str() {
                    "org.luma.Applications" => {
                        let Some(bounds) = launcher_bounds(w) else {
                            continue;
                        };
                        Some(bounds)
                    }
                    "org.luma.Notes" | "org.luma.Settings" | "org.luma.Finder" | "org.luma.About"
                    | "org.luma.Alert" => None,
                    _ => continue,
                };
                let mut rect = scene[i]
                    .geometry(scale)
                    .to_f64()
                    .to_logical(view.scale)
                    .to_i32_round::<i32>();
                if let Some(bounds) = field {
                    rect.loc += bounds.loc;
                    rect.size = bounds.size;
                }
                rect.loc -= (40, 40).into();
                rect.size.w += 80;
                rect.size.h += 80;
                let active = front.as_ref() == Some(w);
                let make = || {
                    (
                        active,
                        PixelShaderElement::new(
                            program.clone(),
                            rect,
                            None,
                            if active { 1. } else { 0.52 },
                            vec![],
                            Kind::Unspecified,
                        ),
                    )
                };
                let cached = self.windows.entry(id).or_insert_with(make);
                if cached.0 != active {
                    *cached = make();
                }
                cached.1.resize(rect, None);
                scene.insert(i + 1, cached.1.clone().into());
            }
        }
        if !app.effects.glass {
            return Ok(());
        }
        let program = self.glass.as_ref().unwrap();
        // Composite back to front so a nearer lens samples the finished window
        // beneath it. Only native sidebar strips need an intermediate texture.
        let mut strips = [None; 4];
        for w in &windows {
            let (slot, width) = match app_id(w).as_str() {
                "org.luma.Notes" => (0, surfaces::NOTES),
                "org.luma.Finder" => (1, surfaces::FINDER),
                "org.luma.Settings" => (2, surfaces::SETTINGS),
                "org.luma.Applications"
                    if launcher_bounds(w).is_some_and(|r| r.size == w.geometry().size) =>
                {
                    (3, surfaces::APP_WIDTH)
                }
                _ => continue,
            };
            let id = Id::from_wayland_resource(top(w).wl_surface());
            if let Some(i) = scene.iter().position(|e| e.id() == &id) {
                strips[slot] = Some((i, width));
            }
        }
        strips.sort_unstable_by(|a, b| b.cmp(a));
        for (lens, strip) in self.sidebars.iter_mut().zip(strips) {
            let Some((i, width)) = strip else {
                *lens = Lens::default();
                continue;
            };
            let mut rect = scene[i]
                .geometry(scale)
                .to_f64()
                .to_logical(view.scale)
                .to_i32_round::<i32>();
            if rect.size.w < width || !(40..=1600).contains(&rect.size.h) {
                *lens = Lens::default();
                continue;
            }
            rect.size.w = width;
            // Skip this window and the shadow inserted immediately after it.
            let start = i + 1 + usize::from(app.effects.shadows);
            let glass = lens.update(
                &mut app.renderer,
                program,
                view.scale,
                rect,
                if width == surfaces::APP_WIDTH {
                    24.
                } else {
                    17.
                },
                (0, 0),
                &scene[start..],
            )?;
            scene.insert(i + 1, glass.into());
        }
        let map = layer_map_for_output(&view.output);
        for (name, lens, radius) in [
            ("luma-dock", &mut self.dock, dock_layout::RADIUS),
        ] {
            let Some(layer) = map.layers().find(|l| l.namespace().starts_with(name)) else {
                *lens = Lens::default();
                continue;
            };
            let id = Id::from_wayland_resource(layer.wl_surface());
            let Some(i) = scene.iter().position(|e| e.id() == &id) else {
                continue;
            };
            let mut rect = scene[i]
                .geometry(scale)
                .to_f64()
                .to_logical(view.scale)
                .to_i32_round::<i32>();
            let mut inset = (0, 0);
            {
                if layer.namespace().ends_with("-auto") && !app.desktops.dock_visible {
                    *lens = Lens::default();
                    continue;
                }
                let Some((x, y, w, h)) =
                    dock_layout::shelf(layer.namespace(), rect.size.w, rect.size.h)
                else {
                    continue;
                };
                // The first Wayland input rectangle tracks the animated shelf.
                // Keep its backing texture at maximum width and move just the rim.
                use smithay::wayland::compositor::SurfaceAttributes;
                let bounds = with_states(layer.wl_surface(), |data| {
                    let mut attrs = data.cached_state.get::<SurfaceAttributes>();
                    attrs
                        .current()
                        .input_region
                        .as_ref()?
                        .rects
                        .first()
                        .map(|(_, r)| *r)
                });
                let pad = dock_layout::PAD;
                if w > h {
                    inset.0 = bounds.map_or(x, |b| b.loc.x.clamp(0, pad));
                    rect.loc.y += y;
                    rect.size = (w + 2 * pad, h).into();
                } else {
                    inset.1 = bounds.map_or(y, |b| b.loc.y.clamp(0, pad));
                    rect.loc.x += x;
                    rect.size = (w, h + 2 * pad).into();
                }
            }
            let glass = lens.update(
                &mut app.renderer,
                program,
                view.scale,
                rect,
                radius,
                inset,
                &scene[i + 1..],
            )?;
            scene.insert(i + 1, glass.into());
        }
        Ok(())
    }
}

// The launcher animates inside a fixed transparent surface. Follow its
// visible field for shadows and sample the backdrop only at full expansion.
fn launcher_bounds(w: &Window) -> Option<Rectangle<i32, Logical>> {
    use smithay::wayland::compositor::SurfaceAttributes;
    let size = w.geometry().size;
    let rect = with_states(top(w).wl_surface(), |data| {
        let mut attrs = data.cached_state.get::<SurfaceAttributes>();
        attrs
            .current()
            .input_region
            .as_ref()?
            .rects
            .first()
            .map(|(_, r)| *r)
    })?;
    (rect.loc.y == 0
        && rect.loc.x >= 0
        && (58..=size.h).contains(&rect.size.h)
        && (560..=size.w).contains(&rect.size.w)
        && rect.loc.x <= size.w - rect.size.w)
        .then_some(rect)
}

type Region = Rectangle<i32, Physical>;
type Stamp = (Id, CommitCounter, Region);

#[derive(Default)]
struct Lens {
    region: Option<Region>,
    inset: (i32, i32),
    sources: Vec<Stamp>,
    texture: Option<GlesTexture>,
    element: Option<TextureShaderElement>,
}

impl Lens {
    fn update(
        &mut self,
        renderer: &mut GlesRenderer,
        program: &GlesTexProgram,
        scale: f64,
        area: Rectangle<i32, Logical>,
        radius: f32,
        inset: (i32, i32),
        scene: &[Draw<'_>],
    ) -> Result<&TextureShaderElement> {
        let region = area.to_physical_precise_round(scale);
        // Diffuse small text behind a sidebar before the final filter. Retain
        // the full-resolution surface for the foreground text and controls.
        let shrink = if radius == 17. || radius == 24. {
            1. / (8. * scale)
        } else {
            1.
        };
        let pixels = region.size.to_f64().upscale(shrink).to_i32_ceil::<i32>();
        let behind = || {
            scene.iter().rev().filter_map(|e| {
                let dst = e.geometry(scale.into());
                let clip = dst.intersection(region)?;
                Some((e, dst, clip))
            })
        };
        // Same ordered sources, commits and positions means the lens is still valid.
        let stamps = || behind().map(|(e, dst, _)| (e.id().clone(), e.current_commit(), dst));
        let stale = self.region != Some(region) || !self.sources.iter().cloned().eq(stamps());
        if stale {
            if self.region.map(|r| r.size) != Some(region.size) {
                self.texture =
                    Some(renderer.create_buffer(Fourcc::Abgr8888, (pixels.w, pixels.h).into())?);
            }
            let texture = self.texture.as_mut().unwrap();
            {
                let mut target = renderer.bind(texture)?;
                let mut frame = renderer.render(&mut target, pixels, Transform::Normal)?;
                frame.clear(
                    [0.14, 0.12, 0.26, 1.0].into(),
                    &[Rectangle::from_size(pixels)],
                )?;
                for (e, mut dst, mut clip) in behind() {
                    clip.loc -= dst.loc;
                    dst.loc -= region.loc;
                    if shrink != 1. {
                        dst = dst.to_f64().upscale(shrink).to_i32_up::<i32>();
                        clip = clip.to_f64().upscale(shrink).to_i32_up::<i32>();
                    }
                    e.draw(&mut frame, e.src(), dst, &[clip], &[])?;
                }
                let _ = frame.finish()?;
            }
            self.sources.clear();
            self.sources.extend(stamps());
            self.region = Some(region);
        }
        if stale || self.inset != inset {
            self.inset = inset;
            let texture = self.texture.as_ref().unwrap();
            let content = TextureRenderElement::from_static_texture(
                Id::new(),
                renderer.context_id(),
                region.loc.to_f64(),
                texture.clone(),
                1,
                Transform::Normal,
                None,
                // Always sample the full backing texture, including at HiDPI.
                Some(Rectangle::from_size(
                    (pixels.w as f64, pixels.h as f64).into(),
                )),
                Some(area.size),
                None,
                Kind::Unspecified,
            );
            self.element = Some(TextureShaderElement::new(
                content,
                program.clone(),
                vec![
                    Uniform::new("extent", (area.size.w as f32, area.size.h as f32)),
                    Uniform::new("radius", radius),
                    Uniform::new("sidebar", if radius == 17. { 1.0_f32 } else { 0.0 }),
                    Uniform::new("inset", (inset.0 as f32, inset.1 as f32)),
                ],
            ));
        }
        Ok(self.element.as_ref().unwrap())
    }
}
