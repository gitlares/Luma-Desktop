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
mod profiles;
mod tabs;
use profiles::Profile;
use tabs::Tab;
const BAR: f32 = 30.;
#[derive(Clone, Copy)]
enum Overlay {
    Profiles,
    Find,
    Confirm(bool),
    Error,
}

const WIDTH: f32 = 744.;
const HEIGHT: f32 = 532.;
fn labels(locale: &str) -> [&'static str; 3] {
    match locale.split(['-', '_', '.']).next() {
        Some("es") => ["Cerrar", "Minimizar", "Ampliar"],
        _ => ["Close", "Minimize", "Zoom"],
    }
}
struct View {
    handle: gpui::AnyWindowHandle,
    tabs: Vec<Tab>,
    active: usize,
    next: usize,
    tx: tabs::Output,
    default: Profile,
    overlay: Option<Overlay>,
    query: String,
    found: bool,
    es: bool,
    drag: Option<usize>,
    focus: FocusHandle,
    labels: [&'static str; 3],
    initial_title: String,
}

// Only the first tab may run a program. Never interpret a command string as shell code.
fn launch(
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> Option<(String, Vec<std::ffi::OsString>)> {
    let mut title = String::from("Terminal");
    let Some(mut flag) = args.next() else {
        return Some((title, Vec::new()));
    };
    if flag == "--title" {
        title = args.next()?.into_string().ok()?;
        flag = args.next()?;
    }
    if flag != "--" && flag != "-e" {
        return None;
    }
    let argv: Vec<_> = args.collect();
    if argv.first()?.is_empty() {
        return None;
    }
    Some((title, argv))
}

#[test]
fn launcher_keeps_argument_boundaries() {
    let parse = |args: &[&str]| launch(args.iter().map(std::ffi::OsString::from));
    assert!(parse(&[]).unwrap().1.is_empty());
    let (title, args) = parse(&[
        "--title",
        "Software Update",
        "--",
        "/usr/bin/demo",
        "a b",
        "$HOME",
    ])
    .unwrap();
    assert_eq!(title, "Software Update");
    assert_eq!(args, ["/usr/bin/demo", "a b", "$HOME"]);
    assert!(parse(&["--"]).is_none());
    assert!(parse(&["--title", "Missing command"]).is_none());
    assert!(parse(&["unexpected"]).is_none());
    assert_eq!(parse(&["-e", "demo"]).unwrap().1, ["demo"]);
}

fn main() -> std::io::Result<()> {
    let request: luma_app::Request = std::env::args_os().skip(1).collect();
    let (title, argv) = launch(request.iter().cloned()).unwrap_or_else(|| {
        eprintln!("Usage: luma-terminal [--title NAME] [-- PROGRAM [ARG...]]");
        std::process::exit(2)
    });
    let Some(owner) = luma_app::activate("org.luma.Terminal", &request)? else {
        return Ok(());
    };
    gpui_platform::application().run(move |cx| {
        owner.listen(cx, |args, cx| {
            if let Some((title, argv)) = launch(args.into_iter()) {
                open(title, argv, cx);
            }
        });
        open(title, argv, cx);
        cx.activate(true);
    });
    Ok(())
}
fn open(title: String, argv: luma_app::Request, cx: &mut gpui::App) {
    let (tx, rx) = tabs::channel();
    let default = Profile::load();
    let Ok(tab) = Tab::open(1, default, geometry(WIDTH, HEIGHT), tx.clone(), argv) else {
        eprintln!("Luma Terminal: PTY unavailable");
        if cx.windows().is_empty() {
            cx.quit()
        }
        return;
    };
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
            w.set_window_title(&title);
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                let lang = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
                    .into_iter()
                    .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
                    .unwrap_or_default();
                cx.observe_window_activation(w, |_: &mut View, _, cx| cx.notify())
                    .detach();
                View::listen(rx, cx);
                let view = cx.weak_entity();
                w.on_window_should_close(cx, move |_, cx| {
                    let _ = view.update(cx, |v: &mut View, cx| v.close(true, cx));
                    false
                });
                View {
                    handle: w.window_handle(),
                    tabs: vec![tab],
                    active: 0,
                    next: 2,
                    tx,
                    default,
                    overlay: None,
                    query: String::new(),
                    found: true,
                    es: labels(&lang)[0] == "Cerrar",
                    drag: None,
                    focus,
                    labels: labels(&lang),
                    initial_title: title,
                }
            })
        },
    )
    .detach_and_log_err(cx);
}
impl View {
    fn close_window(&self, cx: &mut Context<Self>) {
        let h = self.handle;
        cx.defer(move |cx| {
            let _ = h.update(cx, |_, w, _| w.remove_window());
        });
    }
    fn tab(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
    fn close(&mut self, all: bool, cx: &mut Context<Self>) {
        if self
            .tabs
            .iter()
            .enumerate()
            .any(|(i, t)| (all || i == self.active) && t.session.busy())
        {
            self.overlay = Some(Overlay::Confirm(all));
            cx.notify();
        } else if all {
            self.close_window(cx)
        } else {
            self.remove(self.active, cx)
        }
    }
    fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.tabs.len() {
            self.active = i;
            self.overlay = None;
            cx.notify();
        }
    }
    fn search(&mut self, again: bool, cx: &mut Context<Self>) {
        let q = self.query.clone();
        let t = self.tab();
        self.found = t.grid.find(&t.session.term, &q, again);
        cx.notify();
    }
    fn press(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let m = k.modifiers;
        let name = k.key.as_str();
        if let Some(mode) = self.overlay {
            if name == "escape" {
                self.overlay = None;
                cx.notify();
                return;
            }
            match mode {
                Overlay::Find => {
                    match name {
                        "enter" | "return" => {
                            self.search(true, cx);
                            return;
                        }
                        "backspace" => {
                            self.query.pop();
                        }
                        "space" => self.query.push(' '),
                        _ if !m.platform && !m.control => {
                            if let Some(s) = &k.key_char {
                                self.query.push_str(s)
                            }
                        }
                        _ => return,
                    }
                    self.search(false, cx);
                }
                Overlay::Confirm(all) if !e.is_held && (name == "enter" || name == "return") => {
                    if all {
                        self.close_window(cx)
                    } else {
                        self.remove(self.active, cx);
                    }
                }
                _ => {}
            }
            return;
        }
        let cmd = m.platform && !m.control && !m.alt && !m.shift;
        let linux = m.control && m.shift && !m.platform && !m.alt;
        if (cmd || linux) && !e.is_held {
            match name {
                "t" => return self.new_tab(w, cx),
                "n" => return cx.defer(|cx| open("Terminal".into(), vec![], cx)),
                "," => {
                    self.overlay = Some(Overlay::Profiles);
                    cx.notify();
                    return;
                }
                "f" => {
                    self.overlay = Some(Overlay::Find);
                    self.query.clear();
                    self.found = true;
                    cx.notify();
                    return;
                }
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    return self.select((name.as_bytes()[0] - b'1') as usize, cx);
                }
                _ => {}
            }
        }
        if m.control && !m.alt && !m.platform && name == "tab" {
            let n = self.tabs.len();
            return self.select((self.active + if m.shift { n - 1 } else { 1 }) % n, cx);
        }
        let action = if linux {
            match name {
                "c" => Some(CommandAction::Copy),
                "v" => Some(CommandAction::Paste),
                "w" => Some(CommandAction::CloseWindow),
                _ => None,
            }
        } else {
            CommandAction::resolve(k)
        };
        if let Some(action) = action {
            if e.is_held {
                return;
            }
            match action {
                CommandAction::CloseWindow => self.close(false, cx),
                CommandAction::QuitApplication => cx.defer(|cx| {
                    for h in cx.windows() {
                        if let Some(h) = h.downcast::<View>() {
                            let _ = h.update(cx, |v, _, cx| v.close(true, cx));
                        }
                    }
                }),
                CommandAction::Copy => {
                    let tab = self.tab();
                    if let Some(s) = tab.grid.selected(&tab.session.term) {
                        cx.write_to_clipboard(ClipboardItem::new_string(s));
                    }
                }
                CommandAction::Paste => {
                    if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        let _ = self.tab().session.term.send_paste(&s);
                    }
                }
                CommandAction::Clear => {
                    let tab = self.tab();
                    tab.session.term.erase_scrollback_and_viewport();
                    tab.grid.reset();
                    cx.notify();
                }
            }
        } else if let Some((code, mods)) = key(k) {
            let tab = self.tab();
            if tab.grid.reset() {
                cx.notify();
            }
            let _ = tab.session.term.key_down(code, mods);
        }
    }
    fn strip(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut bar = row()
            .h(px(BAR))
            .flex_none()
            .bg(rgb(0x25272d))
            .overflow_hidden();
        for (i, t) in self.tabs.iter().enumerate() {
            let title = t.session.term.get_title();
            let label = if title.is_empty() || title.eq_ignore_ascii_case("wezterm") {
                if t.id == 1 {
                    &self.initial_title
                } else {
                    "Terminal"
                }
            } else {
                title
            };
            bar = bar.child(
                row()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .justify_center()
                    .bg(rgb(if i == self.active { 0x43464f } else { 0x292b31 }))
                    .border_r_1()
                    .border_color(rgb(0x17191e))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(rgb(0xeeeeef))
                            .child(format!("{}  {}", i + 1, label)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            v.drag = v.tabs.get(i).map(|t| t.id);
                            v.select(i, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(move |v, e: &gpui::MouseMoveEvent, _, cx| {
                        if e.dragging()
                            && v.drag == Some(v.tabs[v.active].id)
                            && v.active != i
                            && i < v.tabs.len()
                        {
                            let tab = v.tabs.remove(v.active);
                            v.tabs.insert(i, tab);
                            v.active = i;
                            cx.notify();
                        }
                    })),
            );
        }
        bar
    }
    fn controls(&self, cx: &mut Context<Self>) -> gpui::Div {
        row()
            .w(px(84.))
            .justify_center()
            .gap(px(14.))
            .text_color(rgb(0xe8e9ef))
            .text_size(px(18.))
            .child(
                div()
                    .cursor_pointer()
                    .child("•••")
                    .text_size(px(12.))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            cx.stop_propagation();
                            v.overlay = Some(Overlay::Profiles);
                            cx.notify();
                        }),
                    ),
            )
            .child(div().cursor_pointer().child("+").on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, _, w, cx| {
                    cx.stop_propagation();
                    v.new_tab(w, cx);
                }),
            ))
    }
    fn popover(&self, mode: Overlay, cx: &mut Context<Self>) -> gpui::Div {
        let es = self.es;
        let mut d = row()
            .absolute()
            .top(px(TOP))
            .right(px(12.))
            .gap(px(14.))
            .p(px(12.))
            .rounded(px(12.))
            .bg(rgb(0x363840))
            .text_color(rgb(0xf5f5f7))
            .text_size(px(13.))
            .shadow_lg();
        d = match mode {
            Overlay::Profiles => {
                for p in Profile::ALL {
                    d = d.child(
                        row()
                            .cursor_pointer()
                            .gap(px(5.))
                            .child(
                                div()
                                    .size(px(14.))
                                    .rounded_full()
                                    .bg(rgb(p.background()))
                                    .border_1()
                                    .border_color(rgb(0x888888)),
                            )
                            .child(p.name(es))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    let tab = v.tab();
                                    tab.profile = p;
                                    tab.session.term.set_config(std::sync::Arc::new(p));
                                    v.default = p;
                                    v.overlay = if p.save().is_ok() {
                                        None
                                    } else {
                                        Some(Overlay::Error)
                                    };
                                    cx.notify();
                                }),
                            ),
                    );
                }
                d.child(
                    div()
                        .cursor_pointer()
                        .child(if es { "Buscar" } else { "Find" })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.overlay = Some(Overlay::Find);
                                v.query.clear();
                                v.found = true;
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    div()
                        .cursor_pointer()
                        .child(if es { "Cerrar pestaña" } else { "Close Tab" })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|v, _, _, cx| v.close(false, cx)),
                        ),
                )
            }
            Overlay::Find => d
                .child(if es { "Buscar" } else { "Find" })
                .child(
                    div()
                        .w(px(200.))
                        .truncate()
                        .child(format!("{}│", self.query)),
                )
                .child(if !self.found {
                    if es { "Sin resultados" } else { "No results" }
                } else {
                    "↵"
                }),
            Overlay::Confirm(all) => d
                .child(if es {
                    "¿Terminar los procesos activos?"
                } else {
                    "Terminate running processes?"
                })
                .child(
                    div()
                        .cursor_pointer()
                        .text_color(rgb(0xff9387))
                        .child(if es { "Terminar" } else { "Terminate" })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                if all {
                                    v.close_window(cx)
                                } else {
                                    v.remove(v.active, cx)
                                }
                            }),
                        ),
                ),
            Overlay::Error => d.child(if es {
                "No se pudo completar la acción"
            } else {
                "Unable to complete action"
            }),
        };
        d.child(div().cursor_pointer().child("×").on_mouse_down(
            MouseButton::Left,
            cx.listener(|v, _, _, cx| {
                v.overlay = None;
                cx.notify();
            }),
        ))
    }
}
impl Render for View {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = w.viewport_size();
        let multiple = self.tabs.len() > 1;
        let s = geometry(
            screen.width.into(),
            f32::from(screen.height) - if multiple { BAR } else { 0. },
        );
        let view = cx.weak_entity();
        self.tab().session.resize(s);
        let controls = lights(w, self.labels, move |action, w, cx| match action {
            WindowAction::Close => {
                let _ = view.update(cx, |v, cx| v.close(true, cx));
            }
            WindowAction::Hide => w.minimize_window(),
            WindowAction::Full => w.toggle_fullscreen(),
        });
        div()
            .size_full()
            .rounded(px(15.))
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(rgb(self.tabs[self.active].profile.background()))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::press))
            .on_key_up(cx.listener(|v, e: &gpui::KeyUpEvent, _, _| {
                if v.overlay.is_none()
                    && let Some((code, mods)) = key(&e.keystroke)
                {
                    let _ = v.tab().session.term.key_up(code, mods);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|v, _, _, _| v.drag = None))
            .child(
                row()
                    .h(px(TOP))
                    .flex_none()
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
                            .text_center()
                            .text_size(px(13.))
                            .text_color(rgb(0xf5f5f7))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("Terminal  —  {} × {}", s.cols, s.rows)),
                    )
                    .child(self.controls(cx)),
            )
            .when(multiple, |d| d.child(self.strip(cx)))
            .child({
                let tab = self.tab();
                tab.grid
                    .draw(&tab.session.term, w, cx, multiple, tab.profile)
            })
            .when_some(self.overlay, |d, mode| d.child(self.popover(mode, cx)))
    }
}

#[test]
fn both_catalogs() {
    assert_eq!(labels("es_MX.UTF-8")[0], "Cerrar");
    assert_eq!(labels("en")[0], "Close");
    assert_eq!(labels("unknown"), labels("en"));
}
