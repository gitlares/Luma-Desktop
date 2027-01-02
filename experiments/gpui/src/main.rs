mod dock;
const CALCULATOR_ID: &str = "org.luma.Calculator";
use dock::Dock;
mod about;
mod accounts;
#[cfg(feature = "notifications")]
mod authority;
mod applications;
mod chrome;
mod field;
mod greetd;
mod greeter;
#[path = "../../dock_layout.rs"]
mod dock_layout;
mod finder;
mod places;
mod hardware;
mod launcher;
#[path = "../../lock_rules.rs"]
mod lock_rules;
mod media;
mod menubar;
mod network;
mod note_store;
mod notifications;
#[path = "../../people.rs"]
mod people;
#[path = "../../saver_rules.rs"]
mod saver_rules;
use note_store::Status as SaveStatus;
mod session;
#[path = "../../sessions.rs"]
mod sessions;
mod settings;
mod status;
#[path = "../../surfaces.rs"]
mod surfaces;
mod switch;
mod terminal;
mod wallpaper;
#[path = "../../wallpapers.rs"]
mod wallpapers;
use session::Role;
mod locale;
use locale::ui;
use luma_ui::row;
mod plugins;
mod print_labels;
#[cfg(feature = "notifications")]
mod print;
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
    if let Some("--settings" | "--settings-network" | "--settings-update") =
        args.get(1).map(String::as_str)
    {
        settings::run(&args[1]);
        return;
    }
    if args.get(1).is_some_and(|s| s == "--greeter") {
        greeter::run();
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
    if args.get(1).is_some_and(|s| s == "--about") {
        about::run();
        return;
    }
    if args.get(1).is_some_and(|s| s == "--confirm") {
        if let Some(power) = args.get(2).and_then(|s| about::Power::parse(s)) {
            about::confirm(power);
        }
        return;
    }
    let shell_only = args.iter().any(|a| a == "--shell-only");
    let role = match args.get(1).map(String::as_str) {
        Some("--panel") => Role::Panel,
        Some("--notes") => Role::Notes,
        _ => Role::Combined,
    };
    let notes_owner = if role == Role::Notes {
        match luma_app::activate("org.luma.Notes", &vec![]) {
            Ok(Some(owner)) => Some(owner),
            Ok(None) => return,
            Err(e) => {
                eprintln!("Notes: {e}");
                return;
            }
        }
    } else {
        None
    };
    gpui_platform::application().run(move |cx: &mut App| {
        finish_startup(cx);
        let desk = cx.new(|cx| Desk::new(role, cx));
        if let Some(owner) = notes_owner {
            let notes = desk.clone();
            owner.listen(cx, move |_, cx| {
                notes.update(cx, |desk, cx| desk.action(Action::Show, cx));
                if let Some(w) = cx.windows().first() {
                    let _ = w.update(cx, |_, w, _| w.activate_window());
                }
            });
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
                surfaces::BAR as f32,
            ),
            move |window, cx| {
                eprintln!("Luma GPUI: {:?}", window.gpu_specs());
                cx.new(|cx| menubar::MenuBar::new(panel, cx))
            },
        )
        .detach_and_log_err(cx);
        Dock::open(desk.clone(), cx);
        finder::desktop::watch(cx);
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
/// This program's file, to open another Luma window. An update replaces the file while the
/// desktop runs, and Linux then reports the old one with a suffix. Use the new one.
fn program() -> std::io::Result<std::path::PathBuf> {
    std::env::current_exe().map(replaced)
}
fn replaced(path: std::path::PathBuf) -> std::path::PathBuf {
    match path.to_str().and_then(|p| p.strip_suffix(" (deleted)")) {
        Some(p) => p.into(),
        None => path,
    }
}
#[::core::prelude::v1::test]
fn program_after_update() {
    use std::path::PathBuf;
    assert_eq!(replaced("/a/luma (deleted)".into()), PathBuf::from("/a/luma"));
    assert_eq!(replaced("/a/luma".into()), PathBuf::from("/a/luma"));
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
const CLOCK:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/></svg>"#;
const LOGO: &[u8] = include_bytes!("../../../assets/brand/luma-symbolic.svg");

/// Installed by luma-os, and the note its daily check leaves when a new version exists.
const UPDATER: &str = "/usr/lib/luma/update";
const UPDATE_READY: &str = "/var/lib/luma/update-available";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Settings,
    Network,
    Show,
    Finder,
    Applications,
    Terminal,
    Calculator,
    About,
    Update,
    Lock,
    Power(about::Power),
    New,
    Read,
    Hide,
    Full,
    Close,
    Sidebar,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    body: String,
}
impl Note {
    fn parts(&self) -> (&str, &str) {
        self.body.split_once('\n').unwrap_or((&self.body, ""))
    }
    fn summary(&self) -> (&str, &str) {
        let (title, text) = self.parts();
        let title = title.trim();
        let preview = text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or(&ui().no_text);
        (
            if title.is_empty() {
                &ui().new_note
            } else {
                title
            },
            preview,
        )
    }
}
struct Desk {
    /// Accounts to change to, and those with a session of their own.
    people: Vec<accounts::Account>,
    inside: Vec<u32>,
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
    store: Option<std::sync::Arc<note_store::Store>>,
    save_status: SaveStatus,
    index: usize,
    sidebar: bool,
    menu: Option<usize>,
    active: bool,
    open: bool,
    hidden: bool,
    center: notifications::Center,
    wifi: network::Snapshot,
    wifi_busy: bool,
    battery: Option<status::Battery>,
    sound: Option<status::Sound>,
    media: media::Controls,
    /// Light menu bar text, or none when the wallpaper could not be sampled.
    light: Option<bool>,
    /// Whether a newer version waits, or nothing without luma-update.
    update: Option<bool>,
    about: bool,
    review: Option<String>,
    revision: u64,
    selected: bool,
    cursor: usize,
    history: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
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
            store: None,
            save_status: SaveStatus::Ready,
            cursor: 0,
            notes: match role {
                Role::Panel => Vec::new(),
                Role::Notes => vec![Note {
                    body: String::new(),
                }],
                Role::Combined => [
                    (&ui().welcome, &ui().intro),
                    (&ui().keys, &ui().tips),
                    (&ui().plugins, &ui().about),
                ]
                .into_iter()
                .map(|(title, text)| Note {
                    body: format!("{title}\n{text}"),
                })
                .collect(),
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
            wifi: Default::default(),
            wifi_busy: false,
            battery: None,
            sound: None,
            media: Default::default(),
            light: None,
            update: None,
            about: false,
            review: None,
            revision: 0,
            people: Vec::new(),
            inside: Vec::new(),
        };
        d.load_notes();
        if role != Role::Panel {
            d.reset_edit();
        }
        if role != Role::Combined {
            session::listen(role, cx);
        }
        if role == Role::Notes {
            return d;
        }
        d.light = status::light_text();
        if role == Role::Panel {
            d.people = switch::people();
            Self::refresh_network(cx);
            Self::refresh_sound(cx);
            #[cfg(feature = "notifications")]
            {
                notifications::bus::start(cx);
                print::start(cx);
                status::watch(cx);
            }
        }
        d.battery = status::Battery::read();
        cx.spawn(async move |desk, cx| {
            loop {
                let now = Local::now();
                let wait = 60_050 - (now.second() * 1000 + now.timestamp_subsec_millis()) as i64;
                cx.background_executor()
                    .timer(Duration::from_millis(wait.max(50) as u64))
                    .await;
                // Share the clock's wakeup. A machine without a battery reads nothing.
                let alive = desk.update(cx, |d, cx| {
                    if d.battery.is_some() {
                        Self::refresh_battery(cx);
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        d
    }
    fn remember(&mut self) {
        if self.history.len() >= 64 {
            self.history.remove(0);
        }
        self.history
            .push((self.notes[self.index].body.clone(), self.cursor));
        self.redo.clear();
    }
    fn commit_edit(&mut self, cx: &mut Context<Self>) {
        if self.index != 0 {
            let note = self.notes.remove(self.index);
            self.notes.insert(0, note);
            self.index = 0;
        }
        self.changed();
        self.save_notes(cx);
        cx.notify();
    }
    fn insert_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let used = if self.selected {
            0
        } else {
            self.notes[self.index].body.len()
        };
        if used + text.len() > 8192 {
            return;
        }
        self.remember();
        let body = &mut self.notes[self.index].body;
        if self.selected {
            body.clear();
            self.cursor = 0;
        }
        body.insert_str(self.cursor, text);
        self.cursor += text.len();
        self.commit_edit(cx);
    }
    /// Editing commands from the keyboard and the Edit menu.
    fn edit(&mut self, key: &str, shift: bool, cx: &mut Context<Self>) -> bool {
        if key == "s" {
            if self.save_status == SaveStatus::Unavailable {
                self.load_notes();
            } else {
                self.save_notes(cx);
            }
            cx.notify();
            return true;
        }
        if self.save_status == SaveStatus::Unavailable && !matches!(key, "a" | "c") {
            return false;
        }
        match key {
            "a" => {
                self.selected = true;
                cx.notify();
            }
            "c" | "x" => {
                if self.selected {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.notes[self.index].body.clone(),
                    ));
                    if key == "x" {
                        self.insert_text("", cx);
                    }
                }
            }
            "v" => {
                if let Some(text) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    self.insert_text(&text, cx);
                }
            }
            "z" => {
                let (undo, redo) = if shift {
                    (&mut self.redo, &mut self.history)
                } else {
                    (&mut self.history, &mut self.redo)
                };
                if let Some((prev, cursor)) = undo.pop() {
                    redo.push((
                        std::mem::replace(&mut self.notes[self.index].body, prev),
                        self.cursor,
                    ));
                    self.cursor = cursor;
                    self.commit_edit(cx);
                }
            }
            _ => return false,
        }
        true
    }
    fn reset_edit(&mut self) {
        self.cursor = self.notes[self.index].body.len();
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
        Self::launch_native_with(&[flag], cx)
    }
    fn launch_native_with(args: &[&'static str], cx: &mut Context<Self>) {
        let args = args.to_vec();
        cx.background_executor()
            .spawn(async move {
                if let Ok(path) = program() {
                    if let Ok(mut app) = Command::new(path).args(args).spawn() {
                        let _ = app.wait();
                    }
                }
            })
            .detach();
    }
    fn launch_terminal(cx: &mut Context<Self>) {
        cx.background_executor()
            .spawn(async { terminal::run(&[]) })
            .detach();
    }

    fn launch_calculator(cx: &mut Context<Self>) {
        cx.background_executor()
            .spawn(async move {
                let binary = "luma-calculator";
                let command = program()
                    .ok()
                    .map(|path| path.with_file_name(binary))
                    .filter(|path| path.is_file())
                    .unwrap_or_else(|| binary.into());
                if let Err(err) = Command::new(command).status() {
                    eprintln!("Luma Calculator: {err}");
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
            Action::Calculator => Self::launch_calculator(cx),
            Action::Applications => window_command("applications", ""),
            Action::Finder => Self::launch_native("--finder", cx),
            Action::Terminal => Self::launch_terminal(cx),
            Action::About => self.open_about(cx),
            Action::Lock => window_command("lock", ""),
            Action::Update => Self::launch_native("--settings-update", cx),
            Action::Power(power) => Self::launch_native_with(&["--confirm", power.name()], cx),
            Action::New if self.save_status == SaveStatus::Unavailable => return,
            Action::New => {
                if !self.notes[self.index].body.is_empty() {
                    self.notes.insert(
                        0,
                        Note {
                            body: String::new(),
                        },
                    );
                    self.index = 0;
                    self.reset_edit();
                }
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
/// A dragged application was released outside its window. Only the compositor
/// knows what is under the pointer there.
fn drop_outside(id: &str, file: &std::path::Path) {
    window_command(&format!("drop {id}\t{}", file.display()), "");
}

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
                if d.edit(k.key.as_str(), k.modifiers.shift, cx) {
                    return;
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
            if d.save_status == SaveStatus::Unavailable || k.modifiers.control || k.modifiers.alt {
                return;
            }
            let body = &d.notes[d.index].body;
            let prev = body[..d.cursor]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i);
            let next = d.cursor + body[d.cursor..].chars().next().map_or(0, char::len_utf8);
            match k.key.as_str() {
                "left" | "right" | "home" | "end" | "up" | "down" => {
                    let start = body[..d.cursor].rfind('\n').map_or(0, |i| i + 1);
                    let end = body[d.cursor..]
                        .find('\n')
                        .map_or(body.len(), |i| i + d.cursor);
                    let column = body[start..d.cursor].chars().count();
                    let at =
                        |line: &str| line.chars().take(column).map(char::len_utf8).sum::<usize>();
                    d.cursor = match k.key.as_str() {
                        "left" if d.selected => 0,
                        "right" if d.selected => body.len(),
                        "left" => prev,
                        "right" => next,
                        "home" => start,
                        "end" => end,
                        "up" if start > 0 => {
                            let line = body[..start - 1].rsplit('\n').next().unwrap();
                            start - 1 - line.len() + at(line)
                        }
                        "up" => 0,
                        _ if end < body.len() => {
                            end + 1 + at(body[end + 1..].split('\n').next().unwrap())
                        }
                        _ => body.len(),
                    };
                    d.selected = false;
                    cx.notify();
                }
                "backspace" | "delete" if d.selected => d.insert_text("", cx),
                "backspace" | "delete" => {
                    let range = if k.key == "backspace" {
                        prev..d.cursor
                    } else {
                        d.cursor..next
                    };
                    if !range.is_empty() {
                        d.remember();
                        d.cursor = range.start;
                        d.notes[d.index].body.replace_range(range, "");
                        d.commit_edit(cx);
                    }
                }
                "enter" => d.insert_text("\n", cx),
                "space" => d.insert_text(" ", cx),
                _ => {
                    if let Some(c) = &k.key_char {
                        d.insert_text(c, cx);
                    }
                }
            }
        })
    }
}
impl Render for Notes {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.surface;
        let d = s.desk.read(cx);
        let unavailable = d.save_status == SaveStatus::Unavailable;
        let note = &d.notes[d.index];
        let mut display = note.body.clone();
        if d.active && !d.selected {
            display.insert(d.cursor, '│');
        }
        let (title, text) = display.split_once('\n').unwrap_or((&display, ""));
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
        let retry = matches!(d.save_status, SaveStatus::Failed | SaveStatus::Unavailable);
        let status_desk = s.desk.clone();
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
                                            .id("notes-save-status")
                                            .child(d.note_status())
                                            .when(retry, |label| {
                                                label
                                                    .cursor_pointer()
                                                    .underline()
                                                    .text_color(colors.ink)
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                        cx.stop_propagation()
                                                    })
                                                    .on_click(move |_, _, cx| {
                                                        status_desk.update(cx, |d, cx| {
                                                            d.edit("s", false, cx);
                                                        })
                                                    })
                                            }),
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
        for (i, note) in d.notes.iter().enumerate().filter(|_| !unavailable) {
            let desk = s.desk.clone();
            let (label, preview) = note.summary();
            sidebar = sidebar.child(
                div()
                    .id(i)
                    .cursor_pointer()
                    .rounded(px(10.))
                    .p(px(9.))
                    .mb(px(4.))
                    .when(i == d.index, |s| s.bg(colors.selection))
                    .hover(|s| s.bg(colors.selection))
                    .child(strong().truncate().child(label.to_owned()))
                    .child(
                        div()
                            .mt(px(4.))
                            .truncate()
                            .text_size(px(14.))
                            .text_color(colors.muted)
                            .child(preview.to_owned()),
                    )
                    .on_click(move |_, _, cx| {
                        desk.update(cx, |d, cx| {
                            if i == d.index {
                                return;
                            }
                            if d.notes[d.index].body.is_empty() {
                                d.notes.remove(d.index);
                                d.index = i - usize::from(i > d.index);
                            } else {
                                d.index = i;
                            }
                            d.reset_edit();
                            d.save_notes(cx);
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
                            .when(d.selected, |el| el.bg(colors.selection))
                            .mb(px(10.))
                            .child(if unavailable {
                                ui().notes.clone()
                            } else {
                                title.to_owned()
                            }),
                    )
                    .child(
                        div()
                            .when(d.selected, |el| el.bg(colors.selection))
                            .line_height(px(25.))
                            .text_size(px(17.))
                            .child(if unavailable {
                                ui().notes_unavailable.clone()
                            } else {
                                text.to_owned()
                            }),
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
                    .child(if unavailable {
                        String::new()
                    } else {
                        d.review.clone().unwrap_or_default()
                    }),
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
