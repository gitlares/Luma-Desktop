//! The About window and session alerts. Each runs on demand and exits when closed.
use super::*;
use std::process::Stdio;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Power {
    Sleep,
    Restart,
    ShutDown,
    LogOut,
}
impl Power {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sleep => "sleep",
            Self::Restart => "restart",
            Self::ShutDown => "shut-down",
            Self::LogOut => "log-out",
        }
    }
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Sleep, Self::Restart, Self::ShutDown, Self::LogOut]
            .into_iter()
            .find(|p| p.name() == name)
    }
    /// logind and elogind share this interface, so no particular init is assumed.
    fn method(self) -> Option<&'static str> {
        match self {
            Self::Sleep => Some("Suspend"),
            Self::Restart => Some("Reboot"),
            Self::ShutDown => Some("PowerOff"),
            Self::LogOut => None,
        }
    }
    /// Only a physical session may act on the machine.
    pub fn run(self) -> bool {
        let Some(method) = self.method() else {
            window_command("log-out", "");
            return true;
        };
        std::env::var_os("LUMA_DIRECT").is_some()
            && Command::new("dbus-send")
                .args([
                    "--system",
                    "--print-reply",
                    "--dest=org.freedesktop.login1",
                    "/org/freedesktop/login1",
                    &format!("org.freedesktop.login1.Manager.{method}"),
                    "boolean:true",
                ])
                .stdout(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
    }
}

impl Desk {
    pub fn open_about(&mut self, cx: &mut Context<Self>) {
        if self.about {
            window_command("activate org.luma.About", "");
            return;
        }
        self.about = true;
        cx.spawn(async move |desk, cx| {
            cx.background_executor()
                .spawn(async {
                    if let Ok(path) = std::env::current_exe() {
                        let _ = Command::new(path).arg("--about").status();
                    }
                })
                .await;
            let _ = desk.update(cx, |d, _| d.about = false);
        })
        .detach();
    }
    pub fn sleep(cx: &mut Context<Self>) {
        cx.spawn(async move |desk, cx| {
            let ok = cx
                .background_executor()
                .spawn(async { Power::Sleep.run() })
                .await;
            let _ = desk.update(cx, |d, cx| {
                if !ok {
                    let open = d.menu == Some(notifications::MENU);
                    d.center.post(&ui().system, &ui().power_failed, open);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn window(id: &str, (w, h): (i32, i32), cx: &App) -> WindowOptions {
    WindowOptions {
        app_id: Some(id.into()),
        titlebar: None,
        is_resizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(w as f32), px(h as f32)),
            cx,
        ))),
        ..Default::default()
    }
}
fn frame(c: &settings::Colors) -> Div {
    base()
        .flex()
        .flex_col()
        .items_center()
        .rounded(px(17.))
        .overflow_hidden()
        .border_1()
        .border_color(c.line)
        .bg(c.paper)
        .text_color(c.ink)
        .text_size(px(12.))
        .line_height(px(16.))
}

pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        finish_startup(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = window("org.luma.About", surfaces::ABOUT, cx);
        cx.open_window(options, |w, cx| {
            let title = if hardware::is_mac() {
                &ui().about_mac
            } else {
                &ui().about_computer
            };
            w.set_window_title(title);
            let specs = w.gpu_specs();
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                cx.observe_window_activation(w, |_, _, cx| cx.notify())
                    .detach();
                About {
                    focus,
                    model: hardware::Model::read(),
                    rows: rows(specs),
                    prefs: settings::Preferences::load(),
                }
            })
        })
        .detach_and_log_err(cx);
    });
}
fn rows(specs: Option<GpuSpecs>) -> Vec<(&'static str, String)> {
    let graphics = specs
        .filter(|s| !s.is_software_emulated)
        .map(|s| hardware::adapter(&s.device_name))
        .or_else(hardware::graphics)
        .unwrap_or_default();
    [
        (ui().processor.as_str(), hardware::processor()),
        (&ui().graphics, graphics),
        (&ui().memory, hardware::memory()),
        ("Luma", env!("CARGO_PKG_VERSION").into()),
        (&ui().system, hardware::system()),
        (&ui().kernel, hardware::kernel()),
    ]
    .into_iter()
    .filter(|(_, v)| !v.is_empty())
    .collect()
}

struct About {
    focus: FocusHandle,
    model: hardware::Model,
    rows: Vec<(&'static str, String)>,
    prefs: settings::Preferences,
}

/// Original artwork, drawn from shapes so it stays sharp at any scale.
fn screen(w: f32, h: f32, radius: f32) -> Div {
    div()
        .w(px(w))
        .h(px(h))
        .p(px(5.))
        .rounded_t(px(radius))
        .bg(rgb(0x17171b))
        .child(
            div()
                .relative()
                .size_full()
                .rounded_t(px(radius - 4.))
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .bg(linear_gradient(
                    145.,
                    linear_color_stop(rgb(0x3a2f86), 0.),
                    linear_color_stop(rgb(0xe0588c), 1.),
                ))
                .child(
                    div()
                        .absolute()
                        .left(px(-w * 0.2))
                        .top(px(h * 0.52))
                        .size(px(w * 0.9))
                        .rounded_full()
                        .bg(linear_gradient(
                            160.,
                            linear_color_stop(rgb(0x9357cf), 0.),
                            linear_color_stop(rgb(0x3b2179), 1.),
                        )),
                )
                .child(mark(LOGO, h * 0.3)),
        )
}
fn metal() -> Background {
    linear_gradient(
        180.,
        linear_color_stop(rgb(0xe3e4e8), 0.),
        linear_color_stop(rgb(0xa9abb3), 1.),
    )
}
fn picture(laptop: bool) -> Div {
    let art = div().flex().flex_col().items_center().h(px(116.));
    if laptop {
        art.child(screen(158., 101., 9.)).child(
            div()
                .flex()
                .justify_center()
                .w(px(194.))
                .h(px(8.))
                .rounded_t(px(2.))
                .rounded_b(px(7.))
                .bg(metal())
                .child(
                    div()
                        .w(px(30.))
                        .h(px(3.))
                        .rounded_b(px(3.))
                        .bg(rgb(0x8d8f98)),
                ),
        )
    } else {
        art.child(screen(158., 92., 7.).rounded_b(px(7.)))
            .child(div().w(px(34.)).h(px(15.)).bg(metal()))
            .child(div().w(px(64.)).h(px(4.)).rounded_full().bg(metal()))
    }
}
/// Only Close applies here. The other two stay visible and inert, as on macOS.
fn lights(w: &Window, c: &settings::Colors) -> Div {
    let active = w.is_window_active();
    let dot = |fill: Rgba| div().size(px(14.)).rounded_full().bg(fill);
    row()
        .w_full()
        .h(px(40.))
        .px(px(14.))
        .gap(px(9.))
        .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
        .child(
            div()
                .id("close")
                .group("close")
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(|_, w, _| w.remove_window())
                .child(
                    dot(if active { rgb(0xff5f57) } else { c.selection })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .opacity(0.)
                                .group_hover("close", |s| s.opacity(1.))
                                .child(svg().data(CROSS).size(px(8.)).text_color(rgba(0x18181abf))),
                        ),
                ),
        )
        .child(dot(c.selection))
        .child(dot(c.selection))
}
const CROSS:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="m1.5 1.5 7 7m0-7-7 7" stroke="black" stroke-width="1.7" stroke-linecap="round"/></svg>"#;

impl Render for About {
    fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let c = self.prefs.colors(w);
        let name = if self.model.name.is_empty() {
            ui().computer.clone()
        } else {
            self.model.name.clone()
        };
        let mut facts = div()
            .mt(px(20.))
            .w_full()
            .px(px(16.))
            .flex()
            .flex_col()
            .gap(px(6.));
        for (label, value) in &self.rows {
            facts = facts.child(
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(78.))
                            .flex_none()
                            .text_right()
                            .font_weight(FontWeight::MEDIUM)
                            .child(*label),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(c.muted)
                            .child(value.clone()),
                    ),
            );
        }
        frame(&c)
            .track_focus(&self.focus)
            .on_key_down(|e, w, _| {
                let k = &e.keystroke;
                if k.key == "escape"
                    || (k.modifiers.platform && matches!(k.key.as_str(), "w" | "q"))
                {
                    w.remove_window();
                }
            })
            .child(lights(w, &c))
            .child(picture(self.model.laptop).mt(px(8.)))
            .child(
                strong()
                    .mt(px(16.))
                    .font_family("Inter Display")
                    .text_size(px(24.))
                    .line_height(px(30.))
                    .child(name),
            )
            .child(
                div()
                    .mt(px(2.))
                    .px(px(16.))
                    .text_center()
                    .text_color(c.muted)
                    .child(self.model.detail.clone()),
            )
            .child(facts)
            .child(div().flex_1())
            .child(
                div()
                    .mb(px(16.))
                    .text_size(px(10.))
                    .text_color(c.muted)
                    .child(ui().license.as_str()),
            )
    }
}

pub fn confirm(power: Power) {
    gpui_platform::application().run(move |cx: &mut App| {
        finish_startup(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = window("org.luma.Alert", surfaces::ALERT, cx);
        cx.open_window(options, move |w, cx| {
            w.set_window_title("Luma");
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                Alert {
                    focus,
                    power,
                    state: State::Asking,
                    prefs: settings::Preferences::load(),
                }
            })
        })
        .detach_and_log_err(cx);
    });
}
#[derive(PartialEq)]
enum State {
    Asking,
    Running,
    Failed,
}
struct Alert {
    focus: FocusHandle,
    power: Power,
    state: State,
    prefs: settings::Preferences,
}
impl Alert {
    fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state == State::Running {
            return;
        }
        self.state = State::Running;
        cx.notify();
        let power = self.power;
        cx.spawn_in(window, async move |view, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move { power.run() })
                .await;
            let _ = view.update_in(cx, |v, w, cx| {
                if ok {
                    w.remove_window();
                } else {
                    v.state = State::Failed;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
impl Render for Alert {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.prefs.colors(w);
        let (question, verb) = match self.power {
            Power::ShutDown => (&ui().ask_shut_down, &ui().shut_down),
            Power::LogOut => (&ui().ask_log_out, &ui().log_out),
            _ => (&ui().ask_restart, &ui().restart_computer),
        };
        let button = |id: &'static str, label: &str, main: bool| {
            row()
                .id(id)
                .flex_1()
                .h(px(30.))
                .justify_center()
                .rounded_full()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .bg(if main { c.accent } else { c.selection })
                .text_color(if main { rgb(0xffffff) } else { c.ink })
                .active(|s| s.opacity(0.75))
                .child(label.trim_end_matches('…').to_owned())
        };
        frame(&c)
            .p(px(18.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(
                |v, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                    "escape" => w.remove_window(),
                    "enter" if !e.is_held => v.accept(w, cx),
                    _ => (),
                },
            ))
            .child(
                row()
                    .justify_center()
                    .flex_none()
                    .size(px(52.))
                    .rounded(px(13.))
                    .bg(linear_gradient(
                        145.,
                        linear_color_stop(rgb(0x5b49c4), 0.),
                        linear_color_stop(rgb(0xe0588c), 1.),
                    ))
                    .child(mark(LOGO, 30.)),
            )
            .child(
                strong()
                    .mt(px(14.))
                    .text_size(px(13.))
                    .line_height(px(17.))
                    .text_center()
                    .child(question.as_str()),
            )
            .child(div().mt(px(8.)).text_center().text_color(c.muted).child(
                if self.state == State::Failed {
                    ui().power_failed.as_str()
                } else {
                    ui().ask_detail.as_str()
                },
            ))
            .child(div().flex_1())
            .child(
                row()
                    .w_full()
                    .gap(px(8.))
                    .child(
                        button("cancel", &ui().net_cancel, false)
                            .on_click(|_, w, _| w.remove_window()),
                    )
                    .child(
                        button("accept", verb, true)
                            .on_click(cx.listener(|v, _, w, cx| v.accept(w, cx))),
                    ),
            )
    }
}

#[::core::prelude::v1::test]
fn power_names_round_trip() {
    for p in [Power::Sleep, Power::Restart, Power::ShutDown, Power::LogOut] {
        assert_eq!(Power::parse(p.name()), Some(p));
    }
    assert_eq!(Power::parse("reboot"), None);
    // Virtual sessions and tests never reach the login manager.
    if std::env::var_os("LUMA_DIRECT").is_none() {
        assert!(!Power::Restart.run() && !Power::ShutDown.run() && !Power::Sleep.run());
    }
}
