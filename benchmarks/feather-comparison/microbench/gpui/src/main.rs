#[path = "../../scene.rs"]
mod scene;
use gpui::{prelude::*, *};
use scene::*;
use std::sync::Arc;

struct View {
    c: Config,
    photo: Option<Arc<RenderImage>>,
}
impl Render for View {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let tick = self.c.tick();
        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .font_family("DejaVu Sans Mono")
            .text_color(rgb(INK))
            .bg(rgb(BACK));
        let at = |x: i32, y: i32| div().absolute().left(px(x as f32)).top(px(y as f32));
        ops(&self.c, tick, |op| {
            let child = match op {
                Op::Rect(x, y, w, h, color, a) => at(x, y)
                    .w(px(w as f32))
                    .h(px(h as f32))
                    .bg(rgba((color << 8) | a as u32)),
                Op::Label(x, y, s, text) => at(x, y)
                    .text_size(px(s as f32))
                    .line_height(px(s as f32 * 1.25))
                    .whitespace_nowrap()
                    .child(text),
                Op::Image(x, y, s) => at(x, y)
                    .size(px(s as f32))
                    .child(img(self.photo.clone().unwrap()).size_full()),
            };
            root.extend([child.into_any_element()]);
        });
        eprintln!(
            "draw {} {} {:?}",
            tick,
            self.c.origin.elapsed().as_micros(),
            window.viewport_size()
        );
        root
    }
}
fn main() {
    let c = Config::read();
    gpui_platform::application().run(move |cx: &mut App| {
        let photo = (c.scene == "images").then(|| {
            let mut data = pixels();
            for px in data.chunks_exact_mut(4) {
                px.swap(0, 2)
            }
            Arc::new(RenderImage::new(vec![::image::Frame::new(
                ::image::RgbaImage::from_raw(128, 128, data).unwrap(),
            )]))
        });
        for _ in 0..c.windows {
            let c = c.clone();
            let photo = photo.clone();
            let b = Bounds::centered(None, size(px(c.w as f32), px(c.h as f32)), cx);
            let bounds = if c.w == 1920 && c.h == 1080 {
                WindowBounds::Fullscreen(b)
            } else {
                WindowBounds::Windowed(b)
            };
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(bounds),
                    titlebar: None,
                    ..Default::default()
                },
                move |_, cx| {
                    cx.new(|cx: &mut Context<View>| {
                        if c.rate != 0 {
                            let timer = c.clone();
                            cx.spawn(async move |weak, cx| {
                                loop {
                                    let tick = timer.tick();
                                    cx.background_executor().timer(timer.delay(tick)).await;
                                    if weak.update(cx, |_, cx| cx.notify()).is_err() {
                                        break;
                                    }
                                }
                            })
                            .detach();
                        }
                        View { c, photo }
                    })
                },
            )
            .detach_and_log_err(cx);
        }
        cx.activate(true);
    });
}
