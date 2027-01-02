//! Draws one display. Each has its own pace, damage and cached effects.
use super::*;
use outputs::{Look, Role};

pub(super) struct Canvas {
    pub look: Look,
    /// Something may have changed since the last drawing.
    pub stale: bool,
    pub next: Instant,
    pub period: Duration,
    #[cfg(not(feature = "vulkan-lab"))]
    first: bool,
    #[cfg(not(feature = "vulkan-lab"))]
    locked: bool,
    #[cfg(not(feature = "vulkan-lab"))]
    clear_mirror: u8,
    /// Virtual displays only. Physical ones have two buffers of their own.
    #[cfg(not(feature = "vulkan-lab"))]
    buffer: Option<GlesRenderbuffer>,
    #[cfg(not(feature = "vulkan-lab"))]
    tracker: OutputDamageTracker,
    #[cfg(not(feature = "vulkan-lab"))]
    effects: effects::Effects,
    #[cfg(not(feature = "vulkan-lab"))]
    flow: flow::Flow,
    /// The processor draws the picture, so it has to be finished before it is shown.
    #[cfg(not(feature = "vulkan-lab"))]
    software: bool,
}
/// The largest centered area of an output that keeps the proportions of a picture.
#[cfg(any(not(feature = "vulkan-lab"), test))]
fn contain(picture: (i32, i32), output: (i32, i32)) -> (i32, i32, i32, i32) {
    let zoom = (f64::from(output.0) / f64::from(picture.0))
        .min(f64::from(output.1) / f64::from(picture.1));
    let side = |n: i32, max: i32| ((f64::from(n) * zoom).round() as i32).min(max);
    let (w, h) = (side(picture.0, output.0), side(picture.1, output.1));
    ((output.0 - w) / 2, (output.1 - h) / 2, w, h)
}
impl Canvas {
    #[cfg(feature = "vulkan-lab")]
    pub fn new(look: Look) -> Result<Self> {
        Ok(Self {
            period: period(&look),
            look,
            stale: true,
            next: Instant::now(),
        })
    }
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn new(app: &mut App, look: Look, direct: bool) -> Result<Self> {
        let size = (look.mode.size.w, look.mode.size.h);
        let mut effects = effects::Effects::default();
        effects.prepare(&mut app.renderer, app.effects)?;
        Ok(Self {
            stale: true,
            next: Instant::now(),
            period: period(&look),
            first: true,
            locked: false,
            clear_mirror: 0,
            buffer: if direct {
                None
            } else {
                let format = Fourcc::Abgr8888;
                Some(app.renderer.create_buffer(format, size.into())?)
            },
            tracker: OutputDamageTracker::new(size, look.scale, Transform::Normal),
            effects,
            flow: Default::default(),
            software: direct && software(&mut app.renderer),
            look,
        })
    }
    pub fn due(&self) -> bool {
        self.stale && Instant::now() >= self.next
    }
    /// Reserve this drawing and leave room for the next one.
    pub fn begin(&mut self) {
        let now = Instant::now();
        self.next = if now > self.next + self.period {
            now + self.period
        } else {
            self.next + self.period
        };
        self.stale = false;
    }
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn prepare(&mut self, app: &mut App, mode: mode::Mode) -> Result<()> {
        self.stale = true;
        self.effects.prepare(&mut app.renderer, mode)
    }
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn size(&self) -> (i32, i32) {
        (self.look.mode.size.w, self.look.mode.size.h)
    }
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn buffer(&mut self) -> Option<&mut GlesRenderbuffer> {
        self.buffer.as_mut()
    }
    /// Draws the part of the desktop on this display. `scanout` is the physical back buffer and
    /// the number of frames since it was drawn. Returns whether anything changed.
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn draw(
        &mut self,
        app: &mut App,
        view: Option<&heads::View>,
        papers: &wallpaper::Papers,
        scanout: Option<(&mut Dmabuf, usize)>,
    ) -> Result<bool> {
        let (width, height) = self.size();
        let layers;
        let sample = app.saver.sample(Instant::now());
        if sample.is_some()
            && app.lock.is_none()
            && let Some(next) = app.saver.wake()
        {
            self.next = self.next.max(next);
        }
        let mut extra: Vec<Draw>;
        if app.lock.is_some() {
            self.flow.clear();
            extra = Vec::new();
            if let Some(view) = view {
                app.draw_cursor(view, &mut extra)?;
            }
            let lock = app.lock.as_ref().unwrap();
            extra.extend(lock.scene(self.size(), self.look.scale, papers));
        } else {
            let view = view.ok_or("Missing desktop view")?;
            extra = Vec::new();
            if sample.is_none() {
                self.flow.clear();
                app.draw_cursor(view, &mut extra)?;
            }
            if sample.is_none_or(|s| self.flow.needs_scene(s)) {
                let sliding = app.slide.offset != 0.;
                if !sliding && let Some(win) = app.full_in(view.rect).cloned() {
                    use smithay::backend::renderer::element::AsRenderElements;
                    let windows: Vec<_> = app.current.space.elements().rev().cloned().collect();
                    for w in windows {
                        if w != win && !dialogs::belongs(&w, &win) {
                            continue;
                        }
                        let at = app.current.space.element_location(&w).unwrap()
                            - w.geometry().loc
                            - view.rect.loc;
                        let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = w
                            .render_elements(
                                &mut app.renderer,
                                at.to_physical_precise_round(view.scale),
                                view.scale.into(),
                                1.,
                            );
                        extra.extend(elements.into_iter().map(Draw::from));
                    }
                } else {
                    if sliding {
                        app.slide_scene(view, &mut extra);
                    } else {
                        let scene = space_render_elements(
                            &mut app.renderer,
                            [&app.current.space],
                            &view.output,
                            1.,
                        )?;
                        extra.extend(scene.into_iter().map(Draw::from));
                    }
                    if let Some(bg) = papers.best((width, height)) {
                        let [x, y, w, h] = wallpaper::cover(bg.size, (width, height));
                        let src = Rectangle::new((x, y).into(), (w, h).into());
                        extra.push(
                            TextureRenderElement::from_texture_render_buffer(
                                (0., 0.),
                                &bg.texture,
                                None,
                                Some(src),
                                Some(view.rect.size),
                                Kind::Unspecified,
                            )
                            .into(),
                        );
                    }
                    if let Err(err) = self.effects.decorate(app, view, &mut extra) {
                        eprintln!("Disabling effects: {err}");
                        app.effects = mode::Mode::parse("off").unwrap();
                        app.notify_panel("glass-off");
                        app.dirty = true;
                        return Ok(false);
                    }
                }
            }
            if let (Some(s), Some(bg)) = (sample, papers.best((width, height))) {
                match self.flow.elements(
                    &mut app.renderer,
                    view,
                    (width, height),
                    bg,
                    s,
                    app.saver.prefs,
                    &extra,
                ) {
                    Ok(parts) => {
                        layers = parts;
                        extra.clear();
                        if let Some(overlay) = &layers.1 {
                            extra.push(Draw::Glass(overlay))
                        }
                        extra.push(Draw::Glass(&layers.0));
                    }
                    Err(e) => {
                        eprintln!("Screen saver unavailable: {e}");
                        app.saver.failed = true;
                        app.dirty = true;
                        self.flow.clear();
                        return Ok(false);
                    }
                }
            }
        }
        // Mirrors normally bypass the damage tracker. Never trust pixels from
        // their previous desktop, including when locking for a second time.
        let transition = self.locked != app.lock.is_some();
        self.locked = app.lock.is_some();
        let renderer = &mut app.renderer;
        let (mut fb, age) = match (self.buffer.as_mut(), scanout) {
            (Some(b), _) => (renderer.bind(b)?, usize::from(!self.first)),
            (None, Some((b, age))) => (renderer.bind(b)?, age),
            (None, None) => return Err("Missing output buffer".into()),
        };
        let result = self.tracker.render_output(
            renderer,
            &mut fb,
            if transition { 0 } else { age },
            &extra,
            [0.14, 0.12, 0.26, 1.],
        )?;
        let changed = result.damage.is_some();
        drop(fb);
        if self.software {
            let _ = result.sync.wait();
        }
        if std::mem::take(&mut self.first) {
            wallpaper::release_staging_pages();
        }
        Ok(changed)
    }
    /// Repeats the finished picture of another display, as large as it fits.
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn repeat<T>(
        &mut self,
        renderer: &mut GlesRenderer,
        source: &mut T,
        size: (i32, i32),
        scanout: Option<(&mut Dmabuf, usize)>,
    ) -> Result<()>
    where
        GlesRenderer: Bind<T>,
    {
        use smithay::backend::renderer::{Blit, Frame, Renderer, TextureFilter};
        let output = self.size();
        let source = renderer.bind(source)?;
        let (mut target, fresh) = match (self.buffer.as_mut(), scanout) {
            (Some(b), _) => (Bind::<GlesRenderbuffer>::bind(renderer, b)?, self.first),
            (None, Some((b, age))) => (Bind::<Dmabuf>::bind(renderer, b)?, age == 0),
            (None, None) => return Err("Missing output buffer".into()),
        };
        if self.locked {
            // Both scanout buffers can still contain lock artwork in the margins.
            self.clear_mirror = 2;
        }
        if fresh || self.clear_mirror > 0 {
            self.clear_mirror = self.clear_mirror.saturating_sub(1);
            let area = Rectangle::from_size(output.into());
            let mut frame = renderer.render(&mut target, area.size, Transform::Normal)?;
            frame.clear([0., 0., 0., 1.].into(), &[area])?;
            let _ = frame.finish()?;
        }
        let (x, y, w, h) = contain(size, output);
        renderer.blit(
            &source,
            &mut target,
            Rectangle::from_size(size.into()),
            Rectangle::new((x, y).into(), (w, h).into()),
            if (w, h) == size {
                TextureFilter::Nearest
            } else {
                TextureFilter::Linear
            },
        )?;
        drop((source, target));
        self.locked = false;
        self.first = false;
        // The display waits for the work that has been handed to the driver.
        // SAFETY: no arguments, and the renderer makes its own context current.
        let software = self.software;
        renderer.with_context(|gl| unsafe {
            if software { gl.Finish() } else { gl.Flush() }
        })?;
        Ok(())
    }
}
fn period(look: &Look) -> Duration {
    Duration::from_nanos(1_000_000_000_000 / look.mode.refresh.max(1) as u64)
}
/// Virtual displays copy the picture as soon as it is presented. A processor that draws in
/// the background would leave it half finished there. Graphics cards order this themselves.
#[cfg(not(feature = "vulkan-lab"))]
fn software(renderer: &mut GlesRenderer) -> bool {
    use smithay::backend::renderer::gles::ffi;
    renderer
        .with_context(|gl| {
            // The driver owns this string for the lifetime of the context.
            let name = unsafe { gl.GetString(ffi::RENDERER) };
            !name.is_null()
                && ["llvmpipe", "softpipe"].iter().any(|n| {
                    unsafe { std::ffi::CStr::from_ptr(name.cast()) }
                        .to_string_lossy()
                        .starts_with(n)
                })
        })
        .unwrap_or(false)
}
/// Keep the drawings of displays that did not change.
#[cfg(not(feature = "vulkan-lab"))]
pub(super) fn follow(
    canvases: &mut Vec<Canvas>,
    looks: &[Look],
    app: &mut App,
    direct: bool,
) -> Result<()> {
    let mut old = std::mem::take(canvases);
    for look in looks {
        let alike = |c: &Canvas| {
            let (a, b) = (&c.look, look);
            let mirror = |l: &Look| l.role == Role::Mirror;
            a.name == b.name && (a.mode, a.scale) == (b.mode, b.scale) && mirror(a) == mirror(b)
        };
        let canvas = match old.iter().position(alike) {
            Some(i) => {
                let mut c = old.remove(i);
                c.look = look.clone();
                c.stale = true;
                // A mirror may have to clear other borders.
                c.first |= look.role == Role::Mirror;
                c
            }
            None => Canvas::new(app, look.clone(), direct)?,
        };
        canvases.push(canvas);
    }
    Ok(())
}

#[test]
fn a_mirror_keeps_proportions() {
    assert_eq!(contain((1920, 1080), (1920, 1080)), (0, 0, 1920, 1080));
    assert_eq!(contain((1920, 1080), (2560, 1600)), (0, 80, 2560, 1440));
    assert_eq!(contain((2560, 1600), (1920, 1080)), (96, 0, 1728, 1080));
}
