//! A standalone, on-demand calculator. No panel or compositor imports.
mod model;
use gpui::{prelude::*, *};
use luma_ui::{CommandAction, WindowAction, lights, row};
use model::Calculator;

struct Labels {
    title: &'static str,
    lights: [&'static str; 3],
    error: &'static str,
    decimal: char,
}
const EN: Labels = Labels {
    title: "Calculator",
    lights: ["Close", "Minimize", "Zoom"],
    error: "Error",
    decimal: '.',
};
const ES: Labels = Labels {
    title: "Calculadora",
    lights: ["Cerrar", "Minimizar", "Ampliar"],
    error: "Error",
    decimal: ',',
};
fn labels(lang: &str) -> &'static Labels {
    if lang.split(['-', '_', '.']).next() == Some("es") {
        &ES
    } else {
        &EN
    }
}

struct View {
    calc: Calculator,
    locale: &'static Labels,
    focus: FocusHandle,
}
// Use logical pixels. Leave room for the panel, placement offset and Dock
// on short outputs, including 1080p at double scale.
fn initial_size(display_height: f32) -> Size<Pixels> {
    let height = (display_height - 155.).clamp(385., 518.);
    size(px((height * 336. / 518.).max(250.).round()), px(height))
}

fn main() -> std::io::Result<()> {
    let Some(owner) = luma_app::activate("org.luma.Calculator", &vec![])? else {
        return Ok(());
    };
    let lang = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty()))
        .unwrap_or_default();
    let locale = labels(&lang);
    gpui_platform::application().run(move |cx| {
        owner.listen(cx, |_, cx| {
            if let Some(h) = cx.windows().first() {
                let _ = h.update(cx, |_, w, _| w.activate_window());
            }
        });
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        // Wayland has no primary output. Before placement, fit any attached display.
        let display_height = cx
            .displays()
            .iter()
            .map(|d| f32::from(d.bounds().size.height))
            .reduce(f32::min)
            .unwrap_or(1080.);
        cx.open_window(
            WindowOptions {
                app_id: Some("org.luma.Calculator".into()),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    initial_size(display_height),
                    cx,
                ))),
                window_min_size: Some(size(px(250.), px(385.))),
                titlebar: None,
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |w, cx| {
                w.set_window_title(locale.title);
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    w.focus(&focus, cx);
                    cx.observe_window_activation(w, |_: &mut View, _, cx| cx.notify())
                        .detach();
                    View {
                        calc: Calculator::default(),
                        locale,
                        focus,
                    }
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
fn shortcut(name: &str) -> Option<char> {
    match name {
        "enter" | "return" | "=" | "kp_enter" => Some('='),
        "backspace" | "delete" => Some('b'),
        "escape" | "clear" | "a" => Some('a'),
        "," | "." | "kp_decimal" => Some('.'),
        "x" | "×" | "kp_multiply" => Some('*'),
        "÷" | "kp_divide" => Some('/'),
        "−" | "kp_subtract" => Some('-'),
        "kp_add" => Some('+'),
        "±" => Some('s'),
        other => {
            let s = other.strip_prefix("kp_").unwrap_or(other);
            (s.len() == 1 && "0123456789+-*/%c".contains(s)).then(|| s.as_bytes()[0] as char)
        }
    }
}
impl View {
    fn local(&self, s: String) -> String {
        if self.locale.decimal == ',' {
            s.replace('.', ",")
        } else {
            s
        }
    }
    fn press(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let m = k.modifiers;
        match CommandAction::resolve(k) {
            Some(CommandAction::CloseWindow | CommandAction::QuitApplication) => {
                w.remove_window();
                return;
            }
            Some(CommandAction::Clear) => self.calc.key('a'),
            Some(CommandAction::Copy) if !self.calc.error => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.local(self.calc.display())))
            }
            Some(CommandAction::Paste) => {
                if let Some(s) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    self.calc.paste(&s)
                }
            }
            _ if !m.platform && !m.control && !m.alt => {
                if let Some(op) = k
                    .key_char
                    .as_deref()
                    .and_then(shortcut)
                    .or_else(|| shortcut(&k.key))
                {
                    self.calc.key(op)
                } else {
                    return;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
impl Render for View {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            w.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let (background, number, utility, ink, muted) = if dark {
            (0x252629, 0x46474c, 0x606167, 0xffffff, 0xb9bbc3)
        } else {
            (0xeceef2, 0xffffff, 0xd4d8e0, 0x17191c, 0x555a66)
        };
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        let unit = ((width - 28.) / 4.)
            .min((height - 137.) / 5.)
            .clamp(36., 98.);
        let diameter = unit - 8.;
        let value = if self.calc.error {
            self.locale.error.to_string()
        } else {
            self.local(self.calc.display())
        };
        let scale = ((width - 40.) / (value.len().max(1) as f32 * 0.65)).clamp(12., unit * 0.68);
        let expr = self.local(self.calc.expression());
        let controls = lights(w, self.locale.lights, |a, w, _| match a {
            WindowAction::Close => w.remove_window(),
            WindowAction::Hide => w.minimize_window(),
            WindowAction::Full => w.toggle_fullscreen(),
        });
        let mut grid = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pb(px(18.))
            .items_center();
        let clear = if self.calc.entry.is_empty() || self.calc.error {
            'a'
        } else {
            'c'
        };
        for (line, keys) in [
            [clear, 's', '%', '/'],
            ['7', '8', '9', '*'],
            ['4', '5', '6', '-'],
            ['1', '2', '3', '+'],
            ['b', '0', '.', '='],
        ]
        .into_iter()
        .enumerate()
        {
            let mut r = row().gap(px(8.));
            for (col, key) in keys.into_iter().enumerate() {
                let symbol = match key {
                    'a' => "AC".into(),
                    'c' => "C".into(),
                    's' => "±".into(),
                    'b' => "⌫".into(),
                    '*' => "×".into(),
                    '/' => "÷".into(),
                    '-' => "−".into(),
                    '.' => self.locale.decimal.to_string(),
                    k => k.to_string(),
                };
                let selected = self.calc.entry.is_empty() && self.calc.pending_op() == Some(key);
                let (bg, fg) = if selected {
                    (0xfff3dd, 0xc14c00)
                } else if col == 3 {
                    (0xf47a18, 0xffffff)
                } else if line == 0 {
                    (utility, ink)
                } else {
                    (number, ink)
                };
                r = r.child(
                    row()
                        .id(("key", key as usize))
                        .size(px(diameter))
                        .justify_center()
                        .rounded_full()
                        .bg(rgb(bg))
                        .text_color(rgb(fg))
                        .text_size(px(diameter * 0.39))
                        .border_1()
                        .border_color(rgba(0x77777c20))
                        .shadow_sm()
                        .hover(|v| v.opacity(0.86))
                        .active(|v| v.opacity(0.62))
                        .child(symbol)
                        .on_click(cx.listener(move |view, _, w, cx| {
                            w.focus(&view.focus, cx);
                            view.calc.key(key);
                            cx.notify();
                        })),
                );
            }
            grid = grid.child(r);
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .rounded(px(18.))
            .overflow_hidden()
            .bg(rgb(background))
            .text_color(rgb(ink))
            .font_family("Inter")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::press))
            .child(
                row()
                    .w_full()
                    .h(px(50.))
                    .flex_none()
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
                    .child(controls),
            )
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .px(px(21.))
                    .flex()
                    .flex_col()
                    .justify_end()
                    .child(
                        div()
                            .w_full()
                            .text_right()
                            .truncate()
                            .text_size(px(15.))
                            .text_color(rgb(muted))
                            .child(expr),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_right()
                            .text_size(px(scale))
                            .line_height(px(unit * 0.89))
                            .whitespace_nowrap()
                            .child(value),
                    ),
            )
            .child(grid)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn initial_window_fits_small_displays() {
        assert_eq!(initial_size(1080.), size(px(336.), px(518.)));
        assert_eq!(initial_size(540.), size(px(250.), px(385.)));
        assert_eq!(initial_size(640.).height, px(485.));
    }

    #[::core::prelude::v1::test]
    fn keyboard_and_language() {
        for (s, c) in [
            ("enter", '='),
            ("kp_4", '4'),
            (",", '.'),
            ("escape", 'a'),
            ("backspace", 'b'),
            ("×", '*'),
        ] {
            assert_eq!(shortcut(s), Some(c))
        }
        assert_eq!(labels("es_MX.UTF-8").decimal, ',');
        assert_eq!(labels("fr").title, "Calculator");
    }
}
