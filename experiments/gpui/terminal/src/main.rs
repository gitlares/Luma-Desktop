//! Independent Wayland client. The panel never links the terminal emulator.
mod engine;
mod grid;
use engine::*;
use gpui::{
    Bounds, ClipboardItem, Context, FocusHandle, FontWeight, KeyDownEvent, MouseButton, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, div, linear_color_stop,
    linear_gradient, prelude::*, px, rgb, size,
};
use luma_ui::{CommandAction, WindowAction, lights, row};
use std::io::Read;

const WIDTH: f32 = 744.;
const HEIGHT: f32 = 532.;
fn labels(locale: &str) -> [&'static str; 3] {
    match locale.split(['-', '_', '.']).next() {
        Some("es") => ["Cerrar", "Minimizar", "Ampliar"],
        _ => ["Close", "Minimize", "Zoom"],
    }
}
struct View {
    session: Session,
    focus: FocusHandle,
    labels: [&'static str; 3],
    grid: grid::Grid,
}

fn main() {
    let (session, reader) = Session::open(geometry(WIDTH, HEIGHT)).unwrap_or_else(|e| {
        eprintln!("Luma Terminal: {e}");
        std::process::exit(1)
    });
    gpui_platform::application().run(move |cx| {
        cx.open_window(
            WindowOptions {
                app_id: Some("org.luma.Terminal".into()),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(WIDTH), px(HEIGHT)),
                    cx,
                ))),
                titlebar: None,
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |w, cx| {
                w.set_window_title("Terminal");
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    w.focus(&focus, cx);
                    let lang = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
                        .into_iter()
                        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
                        .unwrap_or_default();
                    cx.observe_window_activation(w, |_: &mut View, _, cx| cx.notify())
                        .detach();
                    View::listen(reader, cx);
                    View {
                        session,
                        focus,
                        labels: labels(&lang),
                        grid: Default::default(),
                    }
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

impl View {
    // Exactly one outstanding read. An idle shell never schedules a timer or redraw.
    fn listen(mut reader: Box<dyn Read + Send>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut bytes = vec![0; 16384];
            loop {
                let (r, b, n) = cx
                    .background_executor()
                    .spawn(async move {
                        let n = reader.read(&mut bytes);
                        (reader, bytes, n)
                    })
                    .await;
                reader = r;
                bytes = b;
                let count = match n {
                    Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Ok(n) if n > 0 => n,
                    _ => {
                        cx.update(|app| app.quit());
                        break;
                    }
                };
                if this
                    .update(cx, |v, cx| {
                        v.session.term.advance_bytes(&bytes[..count]);
                        v.grid.output();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn press(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let t = &mut self.session.term;
        let k = &e.keystroke;
        if let Some(action) = CommandAction::resolve(k) {
            match action {
                CommandAction::Copy => {
                    if let Some(s) = self.grid.selected(t) {
                        cx.write_to_clipboard(ClipboardItem::new_string(s));
                    }
                }
                CommandAction::Paste => {
                    if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        let _ = t.send_paste(&s);
                    }
                }
                CommandAction::Clear => {
                    t.erase_scrollback_and_viewport();
                    self.grid.reset();
                    cx.notify();
                }
                CommandAction::CloseWindow => w.remove_window(),
                CommandAction::QuitApplication => cx.quit(),
            }
        } else if let Some((code, mods)) = key(k) {
            if self.grid.reset() {
                cx.notify();
            }
            let _ = t.key_down(code, mods);
        }
    }
}

impl Render for View {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = w.viewport_size();
        let s = geometry(screen.width.into(), screen.height.into());
        self.session.resize(s);
        let controls = lights(w, self.labels, |action, w, _| match action {
            WindowAction::Close => w.remove_window(),
            WindowAction::Hide => w.minimize_window(),
            WindowAction::Full => w.toggle_fullscreen(),
        });
        div()
            .size_full()
            .rounded(px(15.))
            .overflow_hidden()
            .bg(rgb(0x171a21))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::press))
            .child(
                row()
                    .h(px(TOP))
                    .rounded_t(px(15.))
                    .w_full()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgb(0x393b43), 0.),
                        linear_color_stop(rgb(0x2b2e36), 1.),
                    ))
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
                    .child(controls)
                    .child(
                        div()
                            .flex_1()
                            .mr(px(84.))
                            .text_center()
                            .text_size(px(13.))
                            .text_color(rgb(0xf5f5f7))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("Terminal  —  {} × {}", s.cols, s.rows)),
                    ),
            )
            .child(self.grid.draw(&self.session.term, w, cx))
    }
}

#[test]
fn both_catalogs() {
    assert_eq!(labels("es_MX.UTF-8")[0], "Cerrar");
    assert_eq!(labels("en")[0], "Close");
    assert_eq!(labels("unknown"), labels("en"));
}
