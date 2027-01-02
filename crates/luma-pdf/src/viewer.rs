//! Single-page shared preview. Retain only the displayed frame.
use crate::preview::{Page, Request};
use gpui::{prelude::*, *};
use luma_ui::row;
use std::{path::PathBuf, sync::Arc};

pub struct Viewer {
    path: PathBuf,
    source: Option<Arc<std::fs::File>>,
    tile: bool,
    viewport: (f32, f32),
    spanish: bool,
    index: u32,
    pages: u32,
    zoom: u32,
    requested: Option<(u32, u32, u32)>,
    pending: Option<Request>,
    frame: Option<(Arc<RenderImage>, f32, f32)>,
}
impl Viewer {
    /// Viewport in logical pixels, excluding the 32 px controls.
    pub fn open(path: PathBuf, viewport: (f32, f32), language: &str, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            cx.on_release(|s, cx| s.clear(cx)).detach();
            Self {
                path,
                source: None,
                tile: false,
                viewport,
                spanish: language == "es",
                index: 0,
                pages: 0,
                zoom: 100,
                requested: None,
                pending: None,
                frame: None,
            }
        })
    }
    /// Keep an anonymous portal file alive while the worker reopens it with
    /// an independent offset, including when the view closes during dispatch.
    pub fn open_file(
        file: Arc<std::fs::File>,
        viewport: (f32, f32),
        language: &str,
        cx: &mut App,
    ) -> Entity<Self> {
        use std::os::fd::AsRawFd;
        let path = PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()));
        let view = Self::open(path, viewport, language, cx);
        view.update(cx, |v, _| v.source = Some(file));
        view
    }
    /// The print sidebar uses the same worker and frame lifecycle as Files.
    pub fn thumbnail(
        file: Arc<std::fs::File>,
        index: u32,
        viewport: (f32, f32),
        language: &str,
        cx: &mut App,
    ) -> Entity<Self> {
        let view = Self::open_file(file, viewport, language, cx);
        view.update(cx, |v, _| {
            v.index = index;
            v.tile = true;
        });
        view
    }
    pub fn page_count(&self) -> u32 {
        self.pages
    }
    pub fn show_page(&mut self, index: u32, cx: &mut Context<Self>) {
        self.index = index;
        cx.notify()
    }
    /// Forward unhandled navigation shortcuts from a containing window.
    pub fn key(&mut self, k: &Keystroke, cx: &mut Context<Self>) -> bool {
        let m = k.modifiers;
        if m.alt {
            return false;
        }
        match (m.platform || m.control, k.key.as_str()) {
            (false, "pageup" | "left") => self.index = self.index.saturating_sub(1),
            (false, "pagedown" | "right") => {
                self.index = (self.index + 1).min(self.pages.saturating_sub(1))
            }
            (true, "+" | "=") => self.zoom = (self.zoom + 25).min(300),
            (true, "-") => self.zoom = self.zoom.saturating_sub(25).max(50),
            (true, "0") => self.zoom = 100,
            _ => return false,
        }
        cx.notify();
        true
    }
    fn clear(&mut self, cx: &mut App) {
        if let Some(request) = self.pending.take() {
            request.cancel()
        }
        if let Some((image, _, _)) = self.frame.take() {
            cx.drop_image(image, None)
        }
    }
    fn refresh(&mut self, w: &Window, cx: &mut Context<Self>) {
        let scale = w.scale_factor();
        let factor = scale * self.zoom as f32 / 100.;
        let (width, height) = (
            (self.viewport.0 * factor).ceil() as u32,
            (self.viewport.1 * factor).ceil() as u32,
        );
        let index = self.index;
        let key = (index, width, height);
        if self.requested == Some(key) {
            return;
        }
        self.clear(cx);
        self.requested = Some(key);
        let path = self.path.clone();
        let source = self.source.clone();
        let request = Request::default();
        self.pending = Some(request.clone());
        let render = request.clone();
        let task = cx.background_executor().spawn(async move {
            let _keep_open = source;
            render.render(&path, index, width, height)
        });
        cx.spawn(async move |this, cx| {
            let page = task.await;
            let _ = this.update(cx, move |s, cx| {
                if s.requested != Some(key) || s.pending.as_ref().is_none_or(|p| !p.same(&request))
                {
                    return;
                }
                s.pending = None;
                if let Ok(Page {
                    pages,
                    width,
                    height,
                    bgra,
                }) = page
                {
                    s.pages = pages;
                    if let Some(data) = image::RgbaImage::from_raw(width, height, bgra) {
                        // GPUI expects BGRA, despite the name of the transport type.
                        let image = RenderImage::new([image::Frame::new(data)]);
                        s.frame =
                            Some((Arc::new(image), width as f32 / scale, height as f32 / scale));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
impl Render for Viewer {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh(w, cx);
        if self.tile {
            let mut tile = div().flex().items_center().justify_center().size_full();
            if let Some((image, width, height)) = &self.frame {
                let label = if self.spanish {
                    format!("Página {} de {}", self.index + 1, self.pages)
                } else {
                    format!("Page {} of {}", self.index + 1, self.pages)
                };
                tile = tile.child(
                    div()
                        .relative()
                        .flex_none()
                        .w(px(*width))
                        .h(px(*height))
                        .shadow_md()
                        .bg(white())
                        .child(img(image.clone()).size_full())
                        .child(
                            row()
                                .absolute()
                                .bottom(px(8.))
                                .w_full()
                                .justify_center()
                                .child(
                                    div()
                                        .rounded_full()
                                        .px(px(10.))
                                        .py(px(2.))
                                        .bg(rgba(0xf2f2f4ee))
                                        .text_color(rgb(0x24242a))
                                        .text_size(px(11.))
                                        .child(label),
                                ),
                        ),
                );
            } else if self.pending.is_none() {
                tile = tile.child(if self.spanish {
                    "Página no disponible"
                } else {
                    "Page unavailable"
                });
            }
            return tile;
        }
        let button = |label: &'static str, enabled: bool, change: fn(&mut Self)| {
            row()
                .id(label)
                .w(px(30.))
                .h(px(26.))
                .justify_center()
                .rounded_md()
                .when(!enabled, |d| d.opacity(0.35))
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .hover(|h| h.bg(rgba(0x80808025)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            change(s);
                            cx.notify()
                        }))
                })
                .child(label)
        };
        let controls = row()
            .flex_none()
            .h(px(32.))
            .gap(px(5.))
            .justify_center()
            .child(button("‹", self.index > 0, |s| s.index -= 1))
            .child(if self.pages == 0 {
                "—".to_owned()
            } else {
                format!("{} / {}", self.index + 1, self.pages)
            })
            .child(button("›", self.index + 1 < self.pages, |s| s.index += 1))
            .child(button("−", self.zoom > 50, |s| s.zoom -= 25))
            .child(format!("{}%", self.zoom))
            .child(button("+", self.zoom < 300, |s| s.zoom += 25));
        let mut body = div()
            .id(("pdf-page", self.index as usize))
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_scroll();
        if let Some((image, width, height)) = &self.frame {
            body = body.child(
                row()
                    .flex_none()
                    .w(px(width.max(self.viewport.0)))
                    .h(px(height.max(self.viewport.1)))
                    .justify_center()
                    .child(img(image.clone()).flex_none().w(px(*width)).h(px(*height))),
            );
        } else {
            body = body.child(match (self.pending.is_some(), self.spanish) {
                (true, true) => "Cargando PDF…",
                (true, false) => "Loading PDF…",
                (false, true) => "No se pudo mostrar esta página del PDF.",
                (false, false) => "Could not preview this PDF page.",
            });
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(controls)
            .child(body)
    }
}
