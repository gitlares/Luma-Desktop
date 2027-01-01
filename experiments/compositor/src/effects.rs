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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mode {
    pub glass: bool,
    shadows: bool,
}

impl Mode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "off" | "shadows" | "glass" | "both" => Some(Self {
                glass: matches!(value, "glass" | "both"),
                shadows: matches!(value, "shadows" | "both"),
            }),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Effects {
    shadow: Option<GlesPixelProgram>,
    glass: Option<GlesTexProgram>,
    windows: HashMap<Id, (bool, PixelShaderElement)>,
    bar: Lens,
    dock: Lens,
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
                    UniformName::new("radius", UniformType::_1f),
                ],
            )?);
        }
        if !mode.glass {
            self.bar = Lens::default();
            self.dock = Lens::default();
        }
        if !mode.shadows {
            self.windows.clear();
        }
        Ok(())
    }

    pub fn decorate<'a>(&'a mut self, app: &mut App, scene: &mut Vec<Draw<'a>>) -> Result<()> {
        let scale = app.scale.into();
        if app.effects.shadows {
            let program = self.shadow.as_ref().unwrap();
            self.windows
                .retain(|id, _| scene.iter().any(|e| e.id() == id));
            let front = app.front();
            for w in app.current.space.elements() {
                let id = Id::from_wayland_resource(top(w).wl_surface());
                let Some(i) = scene.iter().position(|e| e.id() == &id) else {
                    continue;
                };
                // Foreign clients may already paint their own shadows or have arbitrary shapes.
                if !self.windows.contains_key(&id)
                    && !matches!(app_id(w).as_str(), "org.luma.Notes" | "org.luma.Settings")
                {
                    continue;
                }
                let mut rect = scene[i]
                    .geometry(scale)
                    .to_f64()
                    .to_logical(app.scale)
                    .to_i32_round::<i32>();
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
        let map = layer_map_for_output(&app.output);
        for (name, lens, radius) in [
            ("luma-panel", &mut self.bar, 0.0),
            ("luma-dock", &mut self.dock, dock_layout::RADIUS),
        ] {
            let Some(layer) = map.layers().find(|l| l.namespace() == name) else {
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
                .to_logical(app.scale)
                .to_i32_round::<i32>();
            if name == "luma-panel" {
                rect.size.h = rect.size.h.min(36);
            } else {
                use dock_layout::*;
                if ![40, 54, 66]
                    .iter()
                    .any(|&n| rect.size.w == width(n) && rect.size.h == height(n))
                {
                    continue;
                }
                rect.loc.y += HEADROOM;
                rect.size.h -= HEADROOM + GUTTER;
            }
            let glass = lens.update(
                &mut app.renderer,
                program,
                app.scale,
                rect,
                radius,
                &scene[i + 1..],
            )?;
            scene.insert(i + 1, glass.into());
        }
        Ok(())
    }
}

type Region = Rectangle<i32, Physical>;
type Stamp = (Id, CommitCounter, Region);

#[derive(Default)]
struct Lens {
    region: Option<Region>,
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
        scene: &[Draw<'_>],
    ) -> Result<&TextureShaderElement> {
        let region = area.to_physical_precise_round(scale);
        let behind = || {
            scene.iter().rev().filter_map(|e| {
                let dst = e.geometry(scale.into());
                let clip = dst.intersection(region)?;
                Some((e, dst, clip))
            })
        };
        // Same ordered sources, commits and positions means the lens is still valid.
        let stamps = || behind().map(|(e, dst, _)| (e.id().clone(), e.current_commit(), dst));
        if self.region != Some(region) || !self.sources.iter().cloned().eq(stamps()) {
            if self.region.map(|r| r.size) != Some(region.size) {
                self.texture = Some(
                    renderer
                        .create_buffer(Fourcc::Abgr8888, (region.size.w, region.size.h).into())?,
                );
            }
            let texture = self.texture.as_mut().unwrap();
            {
                let mut target = renderer.bind(texture)?;
                let mut frame = renderer.render(&mut target, region.size, Transform::Normal)?;
                frame.clear(
                    [0.14, 0.12, 0.26, 1.0].into(),
                    &[Rectangle::from_size(region.size)],
                )?;
                for (e, mut dst, mut clip) in behind() {
                    clip.loc -= dst.loc;
                    dst.loc -= region.loc;
                    e.draw(&mut frame, e.src(), dst, &[clip], &[])?;
                }
                let _ = frame.finish()?;
            }
            let content = TextureRenderElement::from_static_texture(
                Id::new(),
                renderer.context_id(),
                region.loc.to_f64(),
                texture.clone(),
                1,
                Transform::Normal,
                None,
                None,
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
                ],
            ));
            self.sources.clear();
            self.sources.extend(stamps());
            self.region = Some(region);
        }
        Ok(self.element.as_ref().unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_are_independent() {
        for (name, glass, shadows) in [
            ("off", false, false),
            ("glass", true, false),
            ("shadows", false, true),
            ("both", true, true),
        ] {
            assert_eq!(Mode::parse(name), Some(Mode { glass, shadows }));
        }
        assert_eq!(Mode::parse("unknown"), None);
    }
}
