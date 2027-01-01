mod dock;
use dock::Dock;
mod applications;
mod chrome;
#[path = "../../dock_layout.rs"]
mod dock_layout;
mod finder;
mod launcher;
mod network;
mod notifications;
mod session;
mod settings;
#[path = "../../surfaces.rs"]
mod surfaces;
mod wallpaper;
#[path = "../../wallpapers.rs"]
mod wallpapers;
use session::Role;
mod locale;
use locale::ui;
use luma_ui::row;
mod plugins;
use chrono::{Datelike, Local, Timelike};
use gpui::{
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    prelude::*,
    *,
};
use std::{process::Command, time::Duration};

fn layer(name: &str, anchor: Anchor, w: f32, h: f32) -> WindowOptions {
    WindowOptions {
        titlebar: None,
        window_background: WindowBackgroundAppearance::Blurred,
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(w), px(h)),
        ))),
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: name.into(),
            layer: Layer::Top,
            anchor,
            exclusive_zone: Some(px(h)),
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        }),
        ..Default::default()
    }
}

// The first windows initialize font and shader caches. Return unused startup
// pages once, off the UI thread. No per-frame or periodic allocator work.
fn finish_startup(_cx: &App) {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        let executor = _cx.background_executor();
        let delay = executor.timer(Duration::from_secs(2));
        executor
            .spawn(async move {
                delay.await;
                unsafe extern "C" {
                    fn malloc_trim(pad: usize) -> std::ffi::c_int;
                }
                // SAFETY: glibc accepts zero padding and no application pointers.
                unsafe {
                    malloc_trim(0);
                }
            })
            .detach();
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|s| s == "--worker") {
        if let Ok(text) = plugins::worker(&args[2], args[3].parse().unwrap()) {
            print!("{text}");
        } else {
            std::process::exit(1)
        }
        return;
    }
    if let Some("--settings" | "--settings-network") = args.get(1).map(String::as_str) {
        settings::run(args[1] == "--settings-network");
        return;
    }
    if args.get(1).is_some_and(|s| s == "--finder") {
        finder::run();
        return;
    }
    if let Some("--applications" | "--search") = args.get(1).map(String::as_str) {
        launcher::run(args[1] == "--applications");
        return;
    }
    let shell_only = args.iter().any(|a| a == "--shell-only");
    let role = match args.get(1).map(String::as_str) {
        Some("--panel") => Role::Panel,
        Some("--notes") => Role::Notes,
        _ => Role::Combined,
    };
    gpui_platform::application().run(move |cx: &mut App| {
        finish_startup(cx);
        let desk = cx.new(|cx| Desk::new(role, cx));
        if role == Role::Notes {
            // Closing a document window must not discard the session's notes.
            cx.set_quit_mode(QuitMode::Explicit);
            open_notes(desk, cx);
            return;
        }
        if let Some(file) = std::env::var_os("LUMA_WALLPAPER") {
            let mut opts = layer("luma-wallpaper", Anchor::all(), 1280., 800.);
            if let WindowKind::LayerShell(ref mut layer) = opts.kind {
                layer.layer = Layer::Background;
                layer.exclusive_zone = Some(px(-1.));
            }
            cx.open_window(opts, move |_, cx| cx.new(|_| Wallpaper(file.into())))
                .detach_and_log_err(cx);
        }

        let panel = desk.clone();
        cx.open_window(
            layer(
                "luma-panel",
                Anchor::LEFT | Anchor::RIGHT | Anchor::TOP,
                1280.,
                36.,
            ),
            move |window, cx| {
                eprintln!("Luma GPUI: {:?}", window.gpu_specs());
                cx.new(|cx| Surface::new(panel, cx))
            },
        )
        .detach_and_log_err(cx);
        Dock::open(desk.clone(), cx);
        if role == Role::Combined && !shell_only {
            open_notes(desk, cx);
        }
    });
}

struct Wallpaper(std::path::PathBuf);
impl Render for Wallpaper {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        img(self.0.clone()).size_full().object_fit(ObjectFit::Cover)
    }
}
fn open_notes(desk: Entity<Desk>, cx: &mut App) {
    cx.open_window(
        WindowOptions {
            app_id: Some("org.luma.Notes".into()),
            titlebar: None,
            window_background: WindowBackgroundAppearance::Transparent,
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(844.), px(514.)),
                cx,
            ))),
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title(ui().title.as_str());
            cx.new(|cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                cx.observe_window_activation(window, |view: &mut Notes, w, cx| {
                    view.surface.desk.update(cx, |d, cx| {
                        d.active = w.is_window_active();
                        d.menu = None;
                        cx.notify();
                    });
                })
                .detach();
                cx.on_release(|view: &mut Notes, cx| {
                    view.surface.desk.update(cx, |d, cx| {
                        d.open = false;
                        d.active = false;
                        d.hidden = false;
                        d.menu = None;
                        cx.notify()
                    });
                })
                .detach();
                desk.update(cx, |d, cx| {
                    d.open = true;
                    cx.notify()
                });
                Notes {
                    surface: Surface::new(desk, cx),
                    focus,
                    context: false,
                }
            })
        },
    )
    .detach_and_log_err(cx);
}

const INK: u32 = 0x24232c;
const MUTED: u32 = 0x686575;
fn base() -> Div {
    div()
        .font_family("Inter")
        .text_color(rgb(INK))
        .text_size(px(15.))
        .line_height(px(21.))
        .size_full()
}
fn strong() -> Div {
    div().font_weight(FontWeight::SEMIBOLD)
}
fn icon(data: &'static [u8], n: f32) -> impl IntoElement {
    svg().data(data).size(px(n)).text_color(rgb(INK))
}
fn mark(data: &'static [u8], size: f32) -> impl IntoElement {
    svg().data(data).size(px(size)).text_color(white())
}
const PEN:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M13 4H6a3 3 0 0 0-3 3v11a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3v-7M9 15l1-4 9-9 3 3-9 9zM17 4l3 3"/></svg>"#;
const CALC:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round"><rect x="4" y="2" width="16" height="20" rx="4"/><path d="M8 7h8m-8 5h.2m4 0h.2m4 0h.2M8 17h.2m4 0h.2m4 0h.2"/></svg>"#;
const CLOCK:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/></svg>"#;
const LOGO: &[u8] = include_bytes!("../../../assets/brand/luma-symbolic.svg");

#[derive(Clone, Copy)]
enum Action {
    Settings,
    Network,
    Show,
    Finder,
    Applications,
    Terminal,
    Calculator,
    New,
    Read,
    Fault,
    Restart,
    Hide,
    Full,
    Close,
    Sidebar,
}
struct Note {
    title: String,
    body: String,
}
struct Desk {
    role: Role,
    current: usize,
    total: usize,
    app: String,
    opened: String,
    running: dock::Running,
    glass: bool,
    dock_visible: bool,
    prefs: settings::Preferences,
    network: network::Network,
    cycle: Option<(usize, String)>,
    notes: Vec<Note>,
    index: usize,
    sidebar: bool,
    menu: Option<usize>,
    active: bool,
    open: bool,
    hidden: bool,
    center: notifications::Center,
    clock: String,
    clock_fault: bool,
    clock_generation: u64,
    review: Option<String>,
    revision: u64,
    selected: bool,
    history: Vec<String>,
    redo: Vec<String>,
}

impl Desk {
    fn new(role: Role, cx: &mut Context<Self>) -> Self {
        let mut d = Self {
            role,
            current: 1,
            total: 1,
            app: String::new(),
            opened: String::new(),
            running: Default::default(),
            glass: false,
            dock_visible: false,
            prefs: settings::Preferences::load(),
            network: network::Network::Unknown,
            cycle: None,
            notes: if role == Role::Panel {
                Vec::new()
            } else {
                vec![
                    Note {
                        title: ui().welcome.as_str().into(),
                        body: ui().intro.clone(),
                    },
                    Note {
                        title: ui().keys.as_str().into(),
                        body: ui().tips.as_str().into(),
                    },
                    Note {
                        title: ui().plugins.as_str().into(),
                        body: ui().about.as_str().into(),
                    },
                ]
            },
            selected: false,
            history: vec![],
            redo: vec![],
            index: 0,
            sidebar: true,
            menu: None,
            active: false,
            open: false,
            hidden: false,
            center: Default::default(),
            clock: String::new(),
            clock_fault: false,
            clock_generation: 0,
            review: None,
            revision: 0,
        };
        if role != Role::Combined {
            session::listen(role, cx);
        }
        if role == Role::Notes {
            return d;
        }
        if role == Role::Panel {
            Self::refresh_network(cx);
            #[cfg(feature = "notifications")]
            notifications::bus::start(cx);
        }
        d.time(false, cx);
        cx.spawn(async move |desk, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60 - Local::now().second() as u64))
                    .await;
                if desk
                    .update(cx, |d, cx| {
                        if !d.clock_fault {
                            d.time(false, cx)
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        d
    }
    fn time(&mut self, fault: bool, cx: &mut Context<Self>) {
        self.clock_generation += 1;
        let generation = self.clock_generation;
        let now = Local::now();
        let n = if fault {
            1440
        } else {
            now.hour() * 60 + now.minute()
        };
        cx.spawn(async move |desk, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { plugins::invoke("clock", n) })
                .await;
            let _ = desk.update(cx, |d, cx| {
                if d.clock_generation == generation {
                    if !d.clock_fault && result.is_none() {
                        d.center.post(
                            &ui().clock,
                            &ui().clock_off,
                            d.menu == Some(notifications::MENU),
                        );
                    }
                    d.clock_fault = result.is_none();
                    d.clock = result.unwrap_or_else(|| ui().clock_off.as_str().into());
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn remember(&mut self) {
        if self.history.len() >= 64 {
            self.history.remove(0);
        }
        self.history.push(self.notes[self.index].body.clone());
        self.redo.clear();
    }
    fn reset_edit(&mut self) {
        self.history.clear();
        self.redo.clear();
        self.changed();
    }
    fn changed(&mut self) {
        self.selected = false;
        self.review = None;
        self.revision += 1
    }
    fn refresh_network(cx: &mut Context<Self>) {
        cx.spawn(async move |desk, cx| {
            let network = cx
                .background_executor()
                .spawn(async { network::Network::read() })
                .await;
            let _ = desk.update(cx, |d, cx| {
                if d.network != network {
                    d.network = network;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn launch_native(flag: &'static str, cx: &mut Context<Self>) {
        cx.background_executor()
            .spawn(async move {
                if let Ok(path) = std::env::current_exe() {
                    if let Ok(mut app) = Command::new(path).arg(flag).spawn() {
                        let _ = app.wait();
                    }
                }
            })
            .detach();
    }
    fn launch_terminal(cx: &mut Context<Self>) {
        if std::env::var_os("LUMA_NATIVE_TERMINAL").as_deref() == Some(std::ffi::OsStr::new("1")) {
            if let Ok(mut path) = std::env::current_exe() {
                path.set_file_name("luma-terminal");
                if path.is_file() {
                    Self::launch_external(path, cx);
                    return;
                }
            }
            if applications::executable("luma-terminal") {
                Self::launch_external("luma-terminal", cx);
                return;
            }
        }
        Self::launch_external("ptyxis", cx);
    }

    fn launch_external(
        command: impl AsRef<std::ffi::OsStr> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.background_executor()
            .spawn(async move {
                if let Ok(mut app) = Command::new(command).spawn() {
                    let _ = app.wait();
                }
            })
            .detach();
    }

    fn action(&mut self, act: Action, cx: &mut Context<Self>) {
        if self.menu.take().is_some() && self.role == Role::Panel {
            window_command("menu-close", "");
        }
        if self.panel_action(act) {
            cx.notify();
            return;
        }
        match act {
            Action::Show if !self.open => {
                let desk = cx.entity();
                self.open = true;
                cx.defer(move |cx| open_notes(desk, cx));
            }
            Action::Show => {
                window_command(
                    "show",
                    if self.hidden {
                        "[app_id=\"^org[.]luma[.]Notes$\"] scratchpad show"
                    } else {
                        "[app_id=\"^org[.]luma[.]Notes$\"] focus"
                    },
                );
                self.hidden = false;
            }
            Action::Settings => window_command("settings", ""),
            Action::Network => window_command("settings-network", ""),
            Action::Calculator => Self::launch_external("gnome-calculator", cx),
            Action::Applications => window_command("applications", ""),
            Action::Finder => Self::launch_native("--finder", cx),
            Action::Terminal => Self::launch_terminal(cx),
            Action::Fault => self.time(true, cx),
            Action::Restart => self.time(false, cx),
            Action::New => {
                self.notes.insert(
                    0,
                    Note {
                        title: format!("{} {}", ui().note, self.notes.len() + 1),
                        body: String::new(),
                    },
                );
                self.index = 0;
                self.reset_edit();
            }
            Action::Read => {
                let count = self.notes[self.index].body.split_whitespace().count() as u32;
                let revision = self.revision;
                cx.spawn(async move |desk, cx| {
                    let time = cx
                        .background_executor()
                        .spawn(async move { plugins::invoke("reading", count) })
                        .await;
                    let _ = desk.update(cx, |d, cx| {
                        if revision == d.revision {
                            d.review = Some(
                                time.map(|t| {
                                    format!(
                                        "{count} {}   ·   {t} {}",
                                        if count == 1 { &ui().word } else { &ui().words },
                                        ui().duration
                                    )
                                })
                                .unwrap_or_else(|| ui().plugin_off.as_str().into()),
                            );
                            cx.notify()
                        }
                    });
                })
                .detach();
            }
            Action::Hide => {
                self.hidden = true;
                window_command("hide", "[app_id=\"^org[.]luma[.]Notes$\"] move scratchpad")
            }
            Action::Full => window_command(
                "full",
                "[app_id=\"^org[.]luma[.]Notes$\"] fullscreen toggle",
            ),
            Action::Close => window_command("close", "[app_id=\"^org[.]luma[.]Notes$\"] kill"),
            Action::Sidebar => self.sidebar = !self.sidebar,
        }
        cx.notify()
    }
}

// The original Sway lab remains usable as a separate baseline.
fn window_command(action: &str, cmd: &'static str) {
    if let Some(path) = std::env::var_os("LUMA_CONTROL") {
        let send = std::os::unix::net::UnixDatagram::unbound().and_then(|socket| {
            socket.set_nonblocking(true)?;
            socket.send_to(action.as_bytes(), path)
        });
        if let Err(e) = send {
            eprintln!("Luma: {e}")
        }
        return;
    }
    std::thread::spawn(move || {
        let _ = Command::new("swaymsg").args(["-q", cmd]).status();
    });
}
struct Surface {
    desk: Entity<Desk>,
}
struct Notes {
    surface: Surface,
    focus: FocusHandle,
    context: bool,
}
impl Surface {
    fn new<T: 'static>(desk: Entity<Desk>, cx: &mut Context<T>) -> Self {
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();
        Self { desk }
    }
    fn button(&self, id: &'static str, act: Action) -> Stateful<Div> {
        self.control(id, act).hover(|s| s.bg(rgba(0x594fa41e)))
    }
    fn control(&self, id: &'static str, act: Action) -> Stateful<Div> {
        let desk = self.desk.clone();
        row()
            .id(id)
            .cursor_pointer()
            .rounded(px(7.))
            .px(px(9.))
            .py(px(5.))
            .on_click(move |_, _, cx| desk.update(cx, |d, cx| d.action(act, cx)))
    }
}

impl Render for Surface {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let d = self.desk.read(cx);
        let external = d
            .running
            .items
            .iter()
            .find(|e| e.id == d.running.front)
            .map(|e| e.label().chars().take(32).collect::<String>());
        let menus = if d.active {
            vec![
                "",
                ui().notes.as_str(),
                ui().file.as_str(),
                ui().view.as_str(),
                ui().window.as_str(),
            ]
        } else if external.is_some() {
            vec!["", ui().window.as_str()]
        } else {
            vec![""]
        };
        let chosen = d
            .menu
            .filter(|&i| i < menus.len() || i == 5 || i == notifications::MENU);
        let height = if d.cycle.is_some() {
            window
                .display(cx)
                .map(|m| f32::from(m.bounds().size.height) * 0.5 + 86.)
                .unwrap_or(440.)
        } else if chosen == Some(notifications::MENU) {
            window
                .display(cx)
                .map(|m| f32::from(m.bounds().size.height))
                .unwrap_or(600.)
                .clamp(160., 720.)
        } else if chosen.is_some() {
            224.
        } else {
            36.
        };
        if window.viewport_size().height != px(height) {
            window.resize(size(window.viewport_size().width, px(height)))
        }
        let mut bar = row()
            .w_full()
            .h(px(36.))
            .bg(rgba(if d.glass {
                0xffffff00 | (128 + d.prefs.tint.min(100) as u32)
            } else {
                0xfffcfff0
            }))
            .px(px(16.))
            .gap(px(2.));
        for (i, name) in menus.into_iter().enumerate() {
            let desk = self.desk.clone();
            bar = bar.child(
                div()
                    .id(i)
                    .cursor_pointer()
                    .rounded(px(7.))
                    .px(px(10.))
                    .py(px(4.))
                    .when(i < 2, |s| s.font_weight(FontWeight::BOLD))
                    .when(chosen == Some(i), |s| s.bg(rgba(0x28245220)))
                    .hover(|s| s.bg(rgba(0x28245214)))
                    .when(i == 0, |b| b.child(icon(LOGO, 19.)))
                    .when(i != 0, |b| {
                        b.child(external.clone().unwrap_or_else(|| name.to_owned()))
                    })
                    .on_click(move |_, _, cx| {
                        desk.update(cx, |d, cx| {
                            d.menu = if d.menu == Some(i) { None } else { Some(i) };
                            if d.role == Role::Panel {
                                window_command(
                                    if d.menu.is_some() {
                                        "menu-open"
                                    } else {
                                        "menu-close"
                                    },
                                    "",
                                );
                            }
                            cx.notify()
                        })
                    }),
            );
        }
        let label = match d.app.as_str() {
            "calculator" => ui().calculator.as_str(),
            "settings" => ui().settings.as_str(),
            "finder" => ui().finder.as_str(),
            "terminal" => ui().terminal.as_str(),
            _ => "",
        };
        if !label.is_empty() {
            bar = bar.child(strong().ml(px(9.)).child(label));
        }
        let now = Local::now();
        let day = &ui().days[now.weekday().num_days_from_monday() as usize];
        bar = bar.child(div().flex_1());
        if d.role == Role::Panel {
            let desk = self.desk.clone();
            bar = bar.child(
                row()
                    .id("network")
                    .px(px(9.))
                    .mr(px(8.))
                    .h(px(28.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(chosen == Some(5), |s| s.bg(rgba(0x28245220)))
                    .hover(|s| s.bg(rgba(0x28245214)))
                    .child(icon(d.network.symbol(), 21.))
                    .on_click(move |_, _, cx| {
                        desk.update(cx, |d, cx| {
                            d.menu = if d.menu == Some(5) { None } else { Some(5) };
                            if d.menu.is_some() {
                                Desk::refresh_network(cx);
                            }
                            window_command(
                                if d.menu.is_some() {
                                    "menu-open"
                                } else {
                                    "menu-close"
                                },
                                "",
                            );
                            cx.notify();
                        })
                    }),
            );
        }
        let mut time = row()
            .id("notification-clock")
            .cursor_pointer()
            .rounded(px(7.))
            .h(px(28.))
            .px(px(5.))
            .when(chosen == Some(notifications::MENU), |b| {
                b.bg(rgba(0x28245220))
            })
            .hover(|b| b.bg(rgba(0x28245214)))
            .when(d.center.unread, |b| {
                b.child(
                    div()
                        .rounded_full()
                        .size(px(6.))
                        .mr(px(8.))
                        .bg(rgb(0x076bec)),
                )
            });
        if d.prefs.day {
            time = time.child(div().mr(px(6.)).child(day.as_str()));
        }
        if d.prefs.date {
            time = time.child(
                div()
                    .mr(px(12.))
                    .child(now.format(&ui().date_format).to_string()),
            );
        }
        let owner = self.desk.clone();
        bar = bar.child(
            time.child(strong().child(d.clock.clone()))
                .on_click(move |_, _, cx| {
                    owner.update(cx, |d, cx| {
                        d.menu =
                            (d.menu != Some(notifications::MENU)).then_some(notifications::MENU);
                        d.center.unread = false;
                        if d.role == Role::Panel {
                            window_command(
                                if d.menu.is_some() {
                                    "menu-open"
                                } else {
                                    "menu-close"
                                },
                                "",
                            );
                        }
                        cx.notify();
                    })
                }),
        );
        let mut root = base().child(bar);
        if let Some((index, apps)) = &d.cycle {
            return root.child(session::switcher(*index, apps));
        }
        if let Some(i) = chosen {
            let desk = self.desk.clone();
            root = root.child(
                div()
                    .absolute()
                    .top(px(36.))
                    .bottom_0()
                    .w_full()
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        desk.update(cx, |d, cx| {
                            d.menu = None;
                            if d.role == Role::Panel {
                                window_command("menu-close", "");
                            }
                            cx.notify()
                        })
                    }),
            );
            if i == notifications::MENU {
                return root.child(notifications::view(&self.desk, &d.center, height));
            }
            use crate::Action::*;
            let items = match i {
                0 => vec![(ui().settings.as_str(), Settings)],
                1 if !d.active => vec![
                    (ui().minimize.as_str(), Hide),
                    (ui().fullscreen.as_str(), Full),
                    (ui().close_window.as_str(), Close),
                ],
                1 => vec![
                    (ui().new_note.as_str(), New),
                    (ui().reading.as_str(), Read),
                    (ui().fault.as_str(), Fault),
                    (ui().restart.as_str(), Restart),
                ],
                5 => vec![(ui().network_settings.as_str(), Network)],
                2 => vec![
                    (ui().new_note.as_str(), New),
                    (ui().close_window.as_str(), Close),
                ],
                3 => vec![
                    (ui().reading.as_str(), Read),
                    (ui().sidebar.as_str(), Sidebar),
                ],
                _ => vec![
                    (ui().minimize.as_str(), Hide),
                    (ui().fullscreen.as_str(), Full),
                ],
            };
            let mut menu = div()
                .occlude()
                .absolute()
                .top(px(39.))
                .when(i != 5, |b| b.left(px([12., 48., 115., 170., 240.][i])))
                .when(i == 5, |b| b.right(px(12.)))
                .w(px(if i == 5 { 306. } else { 252. }))
                .p(px(6.))
                .rounded(px(13.))
                .bg(rgba(0xfcfbffff))
                .shadow_lg();
            if i == 5 {
                menu = menu
                    .child(strong().p(px(10.)).child(d.network.title()))
                    .child(
                        row()
                            .gap(px(12.))
                            .px(px(10.))
                            .pb(px(14.))
                            .child(icon(d.network.symbol(), 20.))
                            .child(div().flex_1().truncate().child(d.network.details())),
                    )
                    .child(div().h(px(1.)).bg(rgb(0xdadbe4)));
            }
            for (name, act) in items {
                let shortcut = match act {
                    New => "⌘ N",
                    Close => "⌘ W",
                    Hide => "⌘ M",
                    Full => "⌃ ⌘ F",
                    _ => "",
                };
                menu = menu.child(
                    self.button(name, act)
                        .w_full()
                        .h(px(35.))
                        .justify_between()
                        .child(name)
                        .child(div().text_color(rgb(MUTED)).child(shortcut)),
                )
            }
            root = root.child(menu);
        }
        root
    }
}

impl Notes {
    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.key == "escape" {
            self.context = false;
            if window.is_fullscreen() {
                window.toggle_fullscreen();
            }
            self.surface.desk.update(cx, |d, cx| {
                d.menu = None;
                cx.notify()
            });
            cx.notify();
            return;
        }
        self.surface.desk.update(cx, |d, cx| {
            if k.modifiers.platform
                || (k.modifiers.alt && std::env::var_os("LUMA_CONTROL").is_none())
            {
                match k.key.as_str() {
                    "a" => {
                        d.selected = true;
                        cx.notify();
                        return;
                    }
                    "c" | "x" => {
                        if d.selected {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                d.notes[d.index].body.clone(),
                            ));
                            if k.key == "x" {
                                d.remember();
                                d.notes[d.index].body.clear();
                                d.changed();
                                cx.notify()
                            }
                        }
                        return;
                    }
                    "v" => {
                        if let Some(text) = cx.read_from_clipboard().and_then(|v| v.text()) {
                            let used = if d.selected {
                                0
                            } else {
                                d.notes[d.index].body.len()
                            };
                            if used + text.len() <= 8192 {
                                d.remember();
                                if d.selected {
                                    d.notes[d.index].body.clear()
                                }
                                d.notes[d.index].body.push_str(&text);
                                d.changed();
                                cx.notify()
                            }
                        }
                        return;
                    }
                    "z" => {
                        let (undo, redo) = if k.modifiers.shift {
                            (&mut d.redo, &mut d.history)
                        } else {
                            (&mut d.history, &mut d.redo)
                        };
                        if let Some(prev) = undo.pop() {
                            redo.push(std::mem::replace(&mut d.notes[d.index].body, prev));
                            d.changed();
                            cx.notify()
                        }
                        return;
                    }
                    _ => {}
                }
                let act = match k.key.as_str() {
                    "m" => Action::Hide,
                    "w" => Action::Close,
                    "n" => Action::New,
                    "f" if k.modifiers.control => Action::Full,
                    _ => return,
                };
                d.action(act, cx);
                return;
            }
            if k.modifiers.control || k.modifiers.alt {
                return;
            }
            if !matches!(k.key.as_str(), "backspace" | "enter" | "space") && k.key_char.is_none() {
                return;
            }
            d.remember();
            let body = &mut d.notes[d.index].body;
            if d.selected {
                body.clear();
            }
            match k.key.as_str() {
                "backspace" => {
                    body.pop();
                }
                _ if body.len() >= 8192 => return,
                "enter" => body.push('\n'),
                "space" => body.push(' '),
                _ => {
                    if let Some(c) = &k.key_char {
                        body.push_str(c)
                    } else {
                        return;
                    }
                }
            }
            d.changed();
            cx.notify()
        })
    }
}
impl Render for Notes {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.surface;
        let d = s.desk.read(cx);
        let note = &d.notes[d.index];
        let lights = chrome::lights(w, Some(s.desk.clone()));
        let colors = d.prefs.colors(w);
        const SIDEBAR:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="1.5"><rect x="1" y="3" width="18" height="14" rx="3"/><path d="M8 3v14M3 7h3m-3 3h3m-3 3h3"/></svg>"#;
        let button = |id, act, glyph| {
            s.button(id, act)
                .p_0()
                .size(px(36.))
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(colors.line)
                .shadow_sm()
                .bg(colors.paper)
                .child(svg().data(glyph).size(px(19.)).text_color(colors.ink))
        };
        let head = row()
            .h(px(52.))
            .flex_none()
            .rounded_t(px(17.))
            .child(
                row()
                    .h_full()
                    .w(px(surfaces::NOTES as f32))
                    .justify_between()
                    .pr(px(8.))
                    .bg(if d.sidebar { colors.side } else { colors.paper })
                    .when(d.sidebar, |d| d.border_r_1().border_color(colors.line))
                    .rounded_tl(px(17.))
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
                    .child(lights)
                    .child(
                        button(ui().sidebar.as_str(), Action::Sidebar, SIDEBAR)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
                    ),
            )
            .child(
                row()
                    .flex_1()
                    .h_full()
                    .bg(colors.paper)
                    .rounded_tr(px(17.))
                    .border_b_1()
                    .border_color(colors.line)
                    .gap(px(9.))
                    .px(px(12.))
                    .child(
                        row()
                            .flex_1()
                            .h_full()
                            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
                            .child(
                                div()
                                    .child(strong().text_size(px(13.)).child(ui().notes.as_str()))
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .line_height(px(14.))
                                            .text_color(colors.muted)
                                            .child(ui().session.as_str()),
                                    ),
                            ),
                    )
                    .child(button(ui().new_note.as_str(), Action::New, PEN))
                    .child(
                        s.button(ui().reading.as_str(), Action::Read)
                            .h(px(36.))
                            .gap(px(7.))
                            .text_size(px(13.))
                            .rounded_full()
                            .border_1()
                            .border_color(colors.line)
                            .bg(colors.paper)
                            .shadow_sm()
                            .child(svg().data(CLOCK).size(px(17.)).text_color(colors.ink))
                            .child(ui().reading.as_str()),
                    ),
            );
        let mut sidebar = div()
            .w(px(surfaces::NOTES as f32))
            .h_full()
            .px(px(10.))
            .py(px(6.))
            .text_size(px(13.))
            .border_r_1()
            .border_color(colors.line)
            .bg(colors.side)
            .rounded_bl(px(17.));
        for (i, note) in d.notes.iter().enumerate() {
            let desk = s.desk.clone();
            sidebar = sidebar.child(
                div()
                    .id(i)
                    .cursor_pointer()
                    .rounded(px(10.))
                    .p(px(9.))
                    .mb(px(4.))
                    .when(i == d.index, |s| s.bg(colors.selection))
                    .hover(|s| s.bg(colors.selection))
                    .child(strong().child(note.title.clone()))
                    .child(
                        div()
                            .mt(px(4.))
                            .truncate()
                            .text_size(px(14.))
                            .text_color(colors.muted)
                            .child(
                                note.body
                                    .lines()
                                    .next()
                                    .unwrap_or(ui().no_text.as_str())
                                    .to_owned(),
                            ),
                    )
                    .on_click(move |_, _, cx| {
                        desk.update(cx, |d, cx| {
                            d.index = i;
                            d.reset_edit();
                            cx.notify()
                        })
                    }),
            );
        }
        let mut page = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(colors.paper)
            .rounded_br(px(18.))
            .when(!d.sidebar, |e| e.rounded_bl(px(18.)))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("editor")
                    .overflow_y_scroll()
                    .flex_1()
                    .px(px(40.))
                    .py(px(33.))
                    .child(
                        strong()
                            .font_family("Inter Display")
                            .text_size(px(28.))
                            .line_height(px(35.))
                            .mb(px(21.))
                            .child(note.title.clone()),
                    )
                    .child(
                        div()
                            .when(d.selected, |el| el.bg(colors.selection))
                            .line_height(px(25.))
                            .text_size(px(17.))
                            .child(format!("{}{}", note.body, if d.active { "│" } else { "" })),
                    ),
            )
            .child(
                row()
                    .mx(px(36.))
                    .h(px(48.))
                    .text_size(px(14.))
                    .text_color(colors.muted)
                    .border_t_1()
                    .border_color(colors.line)
                    .child(
                        d.review
                            .clone()
                            .unwrap_or_else(|| ui().footer.as_str().into()),
                    ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, _, _, cx| {
                    view.context = true;
                    cx.notify()
                }),
            );
        if self.context {
            page = page.child(
                div()
                    .absolute()
                    .top(px(64.))
                    .right(px(32.))
                    .rounded(px(10.))
                    .bg(colors.paper)
                    .p(px(6.))
                    .shadow_lg()
                    .child(
                        s.button(ui().read.as_str(), Action::Read)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.context = false;
                                cx.notify()
                            }))
                            .child(ui().reading.as_str()),
                    ),
            );
        }
        base()
            .text_color(colors.ink)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| {
                    view.context = false;
                    view.surface.desk.update(cx, |d, cx| {
                        d.selected = false;
                        d.menu = None;
                        cx.notify()
                    });
                    cx.notify()
                }),
            )
            .flex()
            .flex_col()
            .rounded(px(19.))
            .overflow_hidden()
            .border_1()
            .border_color(rgba(0xffffffaf))
            .child(head)
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .when(d.sidebar, |r| {
                        r.child(div().id("list").h_full().overflow_y_scroll().child(sidebar))
                    })
                    .child(page),
            )
    }
}
