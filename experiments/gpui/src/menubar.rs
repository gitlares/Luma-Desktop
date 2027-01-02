//! The menu bar. It redraws on events and once a minute for the clock.
use super::*;
use std::{cell::Cell, rc::Rc};

pub const NETWORK: usize = 10;
pub const SOUND: usize = 11;
pub const BATTERY: usize = 12;
pub const USERS: usize = 14;
const BAR: f32 = surfaces::BAR as f32;
/// Menu metrics measured with AppKit on macOS 27.3, in points.
const ROW: f32 = 24.;
const LINE: f32 = 11.;
const PAD: f32 = 5.;
const WIDE: f32 = 300.;

#[derive(Clone, Debug)]
enum Run {
    Do(Action),
    /// An operation on the front window, checked by the compositor against its owner.
    Front(&'static str),
    /// A command inside the focused application's own menu.
    App(appmenu::Click),
}

#[derive(Clone, Debug)]
enum Entry {
    Line,
    Item(String, &'static str, Run),
    /// A row exported by the focused application.
    App(appmenu::Node),
}
struct Menu {
    title: String,
    entries: Vec<Entry>,
    /// Help carries the search field for every command in the bar.
    help: bool,
}
impl Menu {
    fn new(title: impl Into<String>, entries: Vec<Entry>) -> Self {
        Self {
            title: title.into(),
            entries,
            help: false,
        }
    }
    fn height(&self) -> f32 {
        let rows: f32 = self
            .entries
            .iter()
            .map(|e| if matches!(e, Entry::Line) { LINE } else { ROW })
            .sum();
        rows + 2. * PAD
    }
}
fn item(label: impl Into<String>, keys: &'static str, run: Run) -> Entry {
    Entry::Item(label.into(), keys, run)
}

/// Application IDs behind the short name that the compositor reports.
fn owners<'a>(app: &str, front: &'a str) -> Vec<&'a str> {
    match app {
        "finder" => vec!["org.luma.Finder"],
        "notes" => vec!["org.luma.Notes"],
        "settings" => vec!["org.luma.Settings"],
        "calculator" => vec!["org.gnome.Calculator"],
        // Both terminals share one Dock icon and one name here.
        "terminal" => vec!["org.gnome.Ptyxis", "org.luma.Terminal"],
        _ if front.is_empty()
            || front == "-"
            || matches!(front, "org.luma.About" | "org.luma.Alert") =>
        {
            vec![]
        }
        _ => vec![front],
    }
}
fn app_name(d: &Desk) -> Option<String> {
    if d.running.front == "org.luma.PDF" {return Some("Luma PDF".into())}
    if d.running.front == CALCULATOR_ID {
        return Some(ui().calculator.clone());
    }
    let known = match d.app.as_str() {
        "finder" => &ui().finder,
        "notes" => &ui().notes,
        "settings" => &ui().settings,
        "calculator" => &ui().calculator,
        "terminal" => &ui().terminal,
        _ => {
            let front = *owners("", &d.running.front).first()?;
            let item = d.running.items.iter().find(|e| e.id == front);
            // The catalog may still be loading. Use the readable end of the identifier.
            let name =
                item.map_or_else(|| front.rsplit('.').next().unwrap_or(front), |e| e.label());
            return Some(name.chars().take(32).collect());
        }
    };
    Some(known.clone())
}

/// Whether a newer version waits, or nothing without the updater.
pub(super) fn waiting(updater: &str, note: &str) -> Option<bool> {
    let exists = |path| std::path::Path::new(path).exists();
    exists(updater).then(|| exists(note))
}
fn menus(d: &Desk) -> Vec<Menu> {
    let mut list = titles(d);
    let help = &ui().help;
    // Help closes the bar, after Window, also when the application exports it.
    let mut menu = match list.iter().skip(1).position(|m| &m.title == help) {
        Some(i) => list.remove(i + 1),
        None => Menu::new(help, Vec::new()),
    };
    menu.help = true;
    list.push(menu);
    list
}
fn titles(d: &Desk) -> Vec<Menu> {
    use Run::*;
    let t = ui();
    let mut system = vec![item(&t.about_luma, "", Do(Action::About))];
    if let Some(ready) = d.update {
        let note = if ready { t.update_ready.as_str() } else { "" };
        system.push(item(&t.software_update, note, Do(Action::Update)));
    }
    system.extend([
        Entry::Line,
        item(format!("{}…", t.settings), "", Do(Action::Settings)),
        Entry::Line,
        item(
            &t.restart_computer,
            "",
            Do(Action::Power(about::Power::Restart)),
        ),
        item(&t.shut_down, "", Do(Action::Power(about::Power::ShutDown))),
        Entry::Line,
        item(&t.lock_screen, "⌃⌘Q", Do(Action::Lock)),
        item(&t.log_out, "", Do(Action::Power(about::Power::LogOut))),
    ]);
    let mut list = vec![Menu::new("", system)];
    let Some(name) = app_name(d) else {
        // An empty desktop belongs to Finder.
        list.push(Menu::new(
            &t.finder,
            vec![item(format!("{}…", t.settings), "", Do(Action::Settings))],
        ));
        list.push(Menu::new(
            &t.file,
            vec![item(&t.new_finder, "", Do(Action::Finder))],
        ));
        list.push(Menu::new(&t.go, go()));
        return list;
    };
    list.push(Menu::new(
        &name,
        vec![
            item(format!("{} {name}", t.hide), "⌘H", Front("hide")),
            Entry::Line,
            item(format!("{} {name}", t.quit), "⌘Q", Front("quit")),
        ],
    ));
    let close = item(&t.close_window, "⌘W", Front("close"));
    let full = item(&t.fullscreen, "⌃⌘F", Front("fullscreen"));
    // A menu exported by the application replaces the generic File and View.
    let exported = if d.app == "other" {
        d.external.menus.as_slice()
    } else {
        &[]
    };
    for node in exported {
        if let appmenu::Kind::Sub { rows, .. } = &node.kind {
            let rows = rows.iter().cloned().map(Entry::App).collect();
            list.push(Menu::new(&node.label, rows));
        }
    }
    match d.app.as_str() {
        _ if !exported.is_empty() => (),
        "notes" => {
            list.push(Menu::new(
                &t.file,
                vec![item(&t.new_note, "⌘N", Do(Action::New)), Entry::Line, close],
            ));
            list.push(Menu::new(
                &t.edit,
                vec![
                    item(&t.undo, "⌘Z", Front("edit-z")),
                    item(&t.redo, "⇧⌘Z", Front("edit-Z")),
                    Entry::Line,
                    item(&t.cut, "⌘X", Front("edit-x")),
                    item(&t.copy, "⌘C", Front("edit-c")),
                    item(&t.paste, "⌘V", Front("edit-v")),
                    item(&t.select_all, "⌘A", Front("edit-a")),
                ],
            ));
            list.push(Menu::new(
                &t.view,
                vec![
                    item(&t.sidebar, "", Do(Action::Sidebar)),
                    item(&t.reading, "", Do(Action::Read)),
                    Entry::Line,
                    full,
                ],
            ));
        }
        "finder" => {
            let f = &t.files;
            list.push(Menu::new(
                &t.finder,
                vec![item(format!("{}…", t.settings), "⌘,", Front("edit-,"))],
            ));
            list.push(Menu::new(
                &t.file,
                vec![
                    item(&f.new_window, "⌘N", Front("edit-n")),
                    item(&f.new_folder, "⇧⌘N", Front("edit-N")),
                    item(&f.new_tab, "⌘T", Front("edit-t")),
                    item(&f.open, "⌘O", Front("edit-o")),
                    Entry::Line,
                    item(&f.get_info, "⌘I", Front("edit-i")),
                    item(&f.duplicate, "⌘D", Front("edit-d")),
                    item(&f.show_original, "⌘R", Front("edit-r")),
                    Entry::Line,
                    close,
                ],
            ));
            list.push(Menu::new(
                &t.edit,
                vec![
                    item(&t.undo, "⌘Z", Front("edit-z")),
                    item(&t.redo, "⇧⌘Z", Front("edit-Z")),
                    Entry::Line,
                    item(&t.copy, "⌘C", Front("edit-c")),
                    item(&t.paste, "⌘V", Front("edit-v")),
                    item(&t.select_all, "⌘A", Front("edit-a")),
                ],
            ));
            list.push(Menu::new(
                &t.view,
                vec![
                    item(&f.as_icons, "⌘1", Front("edit-1")),
                    item(&f.as_list, "⌘2", Front("edit-2")),
                    item(&f.as_columns, "⌘3", Front("edit-3")),
                    item(&f.as_gallery, "⌘4", Front("edit-4")),
                    item(&f.view_options, "⌘J", Front("edit-j")),
                    Entry::Line,
                    full,
                ],
            ));
            list.push(Menu::new(
                &t.go,
                vec![
                    item(&f.back, "⌘[", Front("edit-[")),
                    item(&f.forward, "⌘]", Front("edit-]")),
                    Entry::Line,
                    item(&f.recents, "⇧⌘F", Front("edit-F")),
                    item(&ui().home, "⇧⌘H", Front("edit-H")),
                    item(&t.applications, "⇧⌘A", Front("edit-A")),
                    item(&ui().computer, "⇧⌘C", Front("edit-C")),
                    item(&f.go_to_folder, "⇧⌘G", Front("edit-G")),
                    item(&f.connect_server, "⌘K", Front("edit-k")),
                ],
            ));
        }
        _ => {
            list.push(Menu::new(&t.file, vec![close]));
            // Applications without an exported menu still answer the usual shortcuts.
            list.push(Menu::new(
                &t.edit,
                vec![
                    item(&t.undo, "⌘Z", Front("edit-z")),
                    item(&t.redo, "⇧⌘Z", Front("edit-Z")),
                    Entry::Line,
                    item(&t.cut, "⌘X", Front("edit-x")),
                    item(&t.copy, "⌘C", Front("edit-c")),
                    item(&t.paste, "⌘V", Front("edit-v")),
                    item(&t.select_all, "⌘A", Front("edit-a")),
                ],
            ));
            list.push(Menu::new(&t.view, vec![full]));
        }
    }
    if !exported.iter().any(|n| n.label == t.window) {
        list.push(Menu::new(
            &t.window,
            vec![item(&t.minimize, "⌘M", Front("minimize"))],
        ));
    }
    list
}
/// A command found by the Help search.
struct Found {
    place: String,
    label: String,
    run: Run,
}
/// Typing without accents still matches.
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}
const RESULTS: usize = 8;
/// Every enabled command whose name holds all the typed words.
fn search(list: &[Menu], query: &str) -> Vec<Found> {
    fn nodes(at: &str, rows: &[appmenu::Node], out: &mut Vec<Found>) {
        for node in rows.iter().filter(|n| n.enabled) {
            match &node.kind {
                appmenu::Kind::Sub { rows, .. } => {
                    nodes(&format!("{at} › {}", node.label), rows, out)
                }
                appmenu::Kind::Click(click) => out.push(Found {
                    place: at.into(),
                    label: node.label.clone(),
                    run: Run::App(click.clone()),
                }),
                appmenu::Kind::Line => (),
            }
        }
    }
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut all = Vec::new();
    // The system menu is not part of the application.
    for menu in list.iter().skip(1) {
        for entry in &menu.entries {
            match entry {
                Entry::Item(label, _, run) => all.push(Found {
                    place: menu.title.clone(),
                    label: label.clone(),
                    run: run.clone(),
                }),
                Entry::App(node) => nodes(&menu.title, std::slice::from_ref(node), &mut all),
                Entry::Line => (),
            }
        }
    }
    all.retain(|f| {
        let text = fold(&f.label);
        words.iter().all(|w| text.contains(w.as_str()))
    });
    all.truncate(RESULTS);
    all
}
fn go() -> Vec<Entry> {
    vec![item(&ui().applications, "", Run::Do(Action::Applications))]
}

/// "Fri Jan 1  4:28 PM" in English. Spanish uses its own order and 24 hours.
fn clock(now: chrono::DateTime<Local>, day: bool, date: bool) -> (String, String) {
    let mut left = Vec::new();
    if day {
        left.push(ui().days[now.weekday().num_days_from_monday() as usize].clone());
    }
    if date {
        let month = &ui().short_months[now.month0() as usize];
        let text = ui().date_format.replace("{month}", month);
        left.push(text.replace("{day}", &now.day().to_string()));
    }
    (left.join(" "), now.format(&ui().clock_format).to_string())
}

impl Desk {
    /// The single place that opens, changes and closes menus.
    pub fn set_menu(&mut self, next: Option<usize>, cx: &mut Context<Self>) {
        if self.menu == next {
            return;
        }
        if self.role == Role::Panel && self.menu.is_some() != next.is_some() {
            window_command(
                if next.is_some() {
                    "menu-open"
                } else {
                    "menu-close"
                },
                "",
            );
        }
        let was = self.searching();
        self.menu = next;
        if self.role == Role::Panel && was != self.searching() {
            self.query.clear();
            self.pick = 0;
            window_command(
                if was { "menu-search-end" } else { "menu-search" },
                "",
            );
        }
        match next {
            // Two file checks when the menu opens, so nothing has to watch for updates.
            Some(0) => {
                self.update = waiting(UPDATER, UPDATE_READY);
            }
            Some(NETWORK) => {
                Self::refresh_network(cx);
                self.list_networks(cx);
            }
            Some(USERS) => {
                self.people = switch::people();
                self.inside = sessions::running().iter().map(|s| s.uid).collect();
            }
            Some(SOUND) => Self::refresh_sound(cx),
            Some(BATTERY) => Self::refresh_battery(cx),
            Some(notifications::MENU) => self.center.unread = false,
            Some(i) if i >= 2 => {
                // Applications change items and enabled states while in the background.
                let title = menus(self).get(i).map(|m| m.title.clone());
                let open = self
                    .external
                    .menus
                    .iter()
                    .find(|n| Some(&n.label) == title.as_ref())
                    .and_then(|n| match n.kind {
                        appmenu::Kind::Sub { id, .. } => Some(id),
                        _ => None,
                    });
                if open.is_some() {
                    self.load_menu(open, cx);
                }
            }
            _ => (),
        }
        cx.notify();
    }
    fn searching(&self) -> bool {
        self.menu
            .is_some_and(|i| menus(self).get(i).is_some_and(|m| m.help))
    }
    /// A key that the compositor forwarded while Help is open.
    pub fn search_key(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.searching() {
            return;
        }
        let found = search(&menus(self), &self.query);
        match key {
            "Up" => self.pick = self.pick.saturating_sub(1),
            "Down" => self.pick = (self.pick + 1).min(found.len().saturating_sub(1)),
            "Return" => {
                if let Some(f) = found.into_iter().nth(self.pick) {
                    self.run(f.run, cx);
                }
            }
            _ => {
                if key == "BackSpace" {
                    self.query.pop();
                } else if self.query.chars().count() < 40 {
                    self.query.push_str(key);
                }
                self.pick = 0;
            }
        }
        cx.notify();
    }
    /// The compositor reports the focused window's menu, or none.
    pub fn external_menu(&mut self, source: Option<appmenu::Source>, cx: &mut Context<Self>) {
        if self.external.source == source {
            return;
        }
        self.external.source = source;
        self.external.menus.clear();
        self.external.generation += 1;
        self.set_menu(None, cx);
        self.load_menu(None, cx);
        cx.notify();
    }
    fn load_menu(&mut self, open: Option<i32>, cx: &mut Context<Self>) {
        #[cfg(feature = "notifications")]
        {
            let Some(source) = self.external.source.clone() else {
                return;
            };
            let generation = self.external.generation;
            cx.spawn(async move |desk, cx| {
                // A new window can send its address before the menu is filled.
                for wait in [0, 400, 1500] {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(wait))
                        .await;
                    let from = source.clone();
                    let menus = cx
                        .background_executor()
                        .spawn(async move { zbus::block_on(appmenu::load(from, open)) })
                        .await;
                    let done = desk.update(cx, |d, cx| {
                        if d.external.generation != generation {
                            return true;
                        }
                        if menus.is_empty() {
                            return false;
                        }
                        d.external.menus = menus;
                        cx.notify();
                        true
                    });
                    if done.unwrap_or(true) {
                        break;
                    }
                }
            })
            .detach();
        }
        #[cfg(not(feature = "notifications"))]
        let _ = (open, cx);
    }
    fn run(&mut self, run: Run, cx: &mut Context<Self>) {
        self.set_menu(None, cx);
        match run {
            Run::Do(action) => self.action(action, cx),
            Run::App(click) => {
                #[cfg(feature = "notifications")]
                if let Some(source) = self.external.source.clone() {
                    cx.background_executor()
                        .spawn(async move { zbus::block_on(appmenu::activate(source, click)) })
                        .detach();
                }
                #[cfg(not(feature = "notifications"))]
                let _ = click;
            }
            Run::Front(op) => {
                for id in owners(&self.app, &self.running.front) {
                    window_command(&format!("focused {op} {id}"), "");
                }
            }
        }
    }
    /// Show the last results at once, then scan while the menu stays open.
    fn list_networks(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.wifi_busy, true) {
            return;
        }
        cx.spawn(async move |desk, cx| {
            for scan in [false, true] {
                let found = cx
                    .background_executor()
                    .spawn(async move { network::Snapshot::read(scan) })
                    .await;
                let more = desk.update(cx, |d, cx| {
                    let on = found.radio == Some(true);
                    d.wifi = found;
                    cx.notify();
                    on && d.menu == Some(NETWORK)
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
            let _ = desk.update(cx, |d, cx| {
                d.wifi_busy = false;
                cx.notify();
            });
        })
        .detach();
    }
    fn join(&mut self, choice: network::Choice, cx: &mut Context<Self>) {
        if choice.active || !choice.can_join() {
            return;
        }
        self.set_menu(None, cx);
        if !choice.is_direct() {
            // A password needs a keyboard, which the menu bar never takes.
            choice.request();
            window_command("settings-network", "");
            return;
        }
        cx.background_executor()
            .spawn(async move {
                let verb = if choice.connect("") {
                    "network-connected"
                } else {
                    "network-failed"
                };
                window_command(verb, "");
            })
            .detach();
    }
    fn toggle_radio(&mut self, on: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |desk, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { network::set_radio(on) })
                .await;
            let _ = desk.update(cx, |d, cx| {
                if done {
                    d.wifi.radio = Some(on);
                    d.wifi.choices.clear();
                    Self::refresh_network(cx);
                    d.list_networks(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

pub struct MenuBar {
    desk: Entity<Desk>,
    /// Highlighted row and the menu it belongs to.
    hot: Option<(usize, usize)>,
    /// Row under the pointer in an application's menu, through its submenus.
    trail: Vec<usize>,
    /// Left edges of Wi-Fi, sound and battery, as last painted.
    spots: Rc<[Cell<f32>; 5]>,
}

const BLUE_TEXT: u32 = 0xffffff;
const BOLT:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 16"><path d="M7.5 0 1 9h4l-1.2 7L11 6.4H6.8z"/></svg>"#;
macro_rules! speaker {
    ($waves:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 24" fill="none" stroke="black" stroke-width="2.1" stroke-linecap="round"><path d="M2.5 9h4L12 4.2v15.6L6.500 15h-4z" fill="black" stroke-linejoin="round" stroke-width="1.6"/>"#,
            $waves,
            "</svg>"
        )
        .as_bytes()
    };
}
const SILENT: &[u8] = speaker!(r#"<path d="m17 9 6 6m0-6-6 6"/>"#);
const LOW: &[u8] = speaker!(
    r#"<path d="M15.900 9.200q2.200 2.800 0 5.600"/><path d="M19.300 6.600q4.200 5.400 0 10.800M22.700 4.200q6 7.800 0 15.600" opacity=".3"/>"#
);
const MIDDLE: &[u8] = speaker!(
    r#"<path d="M15.900 9.200q2.200 2.800 0 5.600M19.300 6.600q4.200 5.400 0 10.800"/><path d="M22.700 4.200q6 7.800 0 15.600" opacity=".3"/>"#
);
const LOUD: &[u8] = speaker!(
    r#"<path d="M15.900 9.200q2.200 2.800 0 5.600M19.300 6.600q4.200 5.400 0 10.800M22.700 4.200q6 7.800 0 15.600"/>"#
);
fn speaker_icon(s: &status::Sound) -> &'static [u8] {
    match s.level {
        _ if s.muted => SILENT,
        0 => SILENT,
        1..=33 => LOW,
        34..=66 => MIDDLE,
        _ => LOUD,
    }
}
fn glyph(data: &'static [u8], w: f32, h: f32, color: Rgba) -> impl IntoElement {
    svg().data(data).w(px(w)).h(px(h)).text_color(color)
}
fn fade(color: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..color }
}
fn battery_icon(b: &status::Battery, ink: Rgba) -> Div {
    let fill = if b.charging {
        rgb(0x34c759)
    } else if b.level <= 20 && !b.adapter {
        rgb(0xff3b30)
    } else {
        ink
    };
    row()
        .gap(px(1.))
        .child(
            div()
                .relative()
                .w(px(24.))
                .h(px(12.))
                .rounded(px(3.5))
                .border_1()
                .border_color(fade(ink, 0.55))
                .child(
                    div()
                        .absolute()
                        .left(px(1.))
                        .top(px(1.))
                        .h(px(8.))
                        .rounded(px(1.5))
                        .w(px(20. * f32::from(b.level.min(100)) / 100.))
                        .bg(fill),
                )
                .when(b.charging, |d| {
                    d.child(row().absolute().size_full().justify_center().child(glyph(
                        BOLT,
                        7.5,
                        10.,
                        rgb(0x111316),
                    )))
                }),
        )
        .child(
            div()
                .w(px(1.5))
                .h(px(4.))
                .rounded_r(px(1.5))
                .bg(fade(ink, 0.5)),
        )
}

impl MenuBar {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();
        Self {
            desk,
            hot: None,
            trail: Vec::new(),
            spots: Default::default(),
        }
    }
    /// A bar title or status icon. Press opens, a second press closes, sliding switches.
    fn cell(&self, id: usize, open: Option<usize>, ink: Rgba, cx: &Context<Self>) -> Div {
        row()
            .relative()
            .h_full()
            .flex_none()
            .when(open == Some(id), |b| {
                b.child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .bottom(px(4.))
                        .left_0()
                        .right_0()
                        .rounded_full()
                        .bg(fade(ink, 0.18)),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, _, _, cx| {
                    cx.stop_propagation();
                    v.hot = None;
                    v.trail.clear();
                    v.desk.update(cx, |d, cx| {
                        d.set_menu((d.menu != Some(id)).then_some(id), cx);
                    });
                }),
            )
            .when(open.is_some_and(|o| o != id), |b| {
                b.on_mouse_move(cx.listener(move |v, _, _, cx| {
                    v.hot = None;
                    v.trail.clear();
                    v.desk.update(cx, |d, cx| d.set_menu(Some(id), cx));
                }))
            })
    }
    fn heat(&mut self, next: Option<(usize, usize)>, cx: &mut Context<Self>) {
        if self.hot != next {
            self.hot = next;
            cx.notify();
        }
    }
    /// A row chosen on release, so both clicking and press, drag and release work.
    fn choice(
        &self,
        at: (usize, usize),
        c: &settings::Colors,
        cx: &Context<Self>,
        act: impl Fn(&mut Desk, &mut Context<Desk>) + 'static,
    ) -> Div {
        row()
            .w_full()
            .h(px(ROW))
            .flex_none()
            .px(px(11.))
            .rounded(px(7.))
            .when(self.hot == Some(at), |b| {
                b.bg(c.accent).text_color(rgb(BLUE_TEXT))
            })
            .on_mouse_move(cx.listener(move |v, _, _, cx| v.heat(Some(at), cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |v, _, _, cx| {
                    v.hot = None;
                    v.desk.update(cx, |d, cx| act(d, cx));
                }),
            )
    }
    fn sheet(&self, c: &settings::Colors, cx: &Context<Self>) -> Stateful<Div> {
        div()
            .id("sheet")
            .occlude()
            .absolute()
            .top(px(BAR))
            .p(px(PAD))
            .rounded(px(12.))
            .bg(c.paper)
            .border_1()
            .border_color(c.line)
            .shadow_lg()
            .text_size(px(13.))
            .line_height(px(16.))
            .font_weight(FontWeight::NORMAL)
            .text_color(c.ink)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_hover(cx.listener(|v, over, _, cx| {
                if !over {
                    v.heat(None, cx)
                }
            }))
    }
    /// Rows of an application's menu. A hovered submenu opens beside its row.
    fn exported(
        &self,
        id: usize,
        nodes: Vec<&appmenu::Node>,
        path: &[usize],
        c: &settings::Colors,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        use appmenu::Kind;
        let gutter = nodes.iter().any(|n| n.checked);
        let mut out = Vec::with_capacity(nodes.len());
        for (i, node) in nodes.into_iter().enumerate() {
            if matches!(node.kind, Kind::Line) {
                out.push(line(c).into_any_element());
                continue;
            }
            let mut at = path.to_vec();
            at.push(i);
            let hot = node.enabled && self.trail.starts_with(&at);
            let hover = at.clone();
            let lazy = match &node.kind {
                Kind::Sub { id, rows } if rows.is_empty() => Some(*id),
                _ => None,
            };
            let mut entry = row()
                .relative()
                .w_full()
                .h(px(ROW))
                .flex_none()
                .px(px(11.))
                .rounded(px(7.))
                .justify_between()
                .gap(px(28.))
                .whitespace_nowrap()
                .when(!node.enabled, |r| r.text_color(c.muted).opacity(0.6))
                .when(hot, |r| r.bg(c.accent).text_color(rgb(BLUE_TEXT)))
                .on_mouse_move(cx.listener(move |v, _, _, cx| {
                    if v.trail != hover {
                        v.trail = hover.clone();
                        if let Some(sub) = lazy {
                            v.desk.update(cx, |d, cx| d.load_menu(Some(sub), cx));
                        }
                        cx.notify();
                    }
                }))
                .child(
                    row()
                        .when(gutter, |r| {
                            r.child(div().w(px(16.)).child(if node.checked { "✓" } else { "" }))
                        })
                        .child(node.label.clone()),
                );
            entry = match &node.kind {
                Kind::Sub { rows, .. } => entry.child("›").when(hot && !rows.is_empty(), |r| {
                    let inner = self.exported(id, rows.iter().collect(), &at, c, cx);
                    r.child(
                        div().absolute().top(px(-PAD - BAR)).left(relative(1.)).child(
                            self.sheet(c, cx).left_0().min_w(px(200.)).children(inner),
                        ),
                    )
                }),
                _ => entry.child(
                    div()
                        .when(!hot, |k| k.text_color(c.muted))
                        .child(node.keys.clone()),
                ),
            };
            if let Kind::Click(click) = &node.kind
                && node.enabled
            {
                let click = click.clone();
                entry = entry.on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |v, _, _, cx| {
                        v.trail.clear();
                        v.desk
                            .update(cx, |d, cx| d.run(Run::App(click.clone()), cx));
                    }),
                );
            }
            out.push(entry.into_any_element());
        }
        out
    }
    /// The search field, then either matches or the application's own Help rows.
    fn help(
        &self,
        id: usize,
        menu: &Menu,
        c: &settings::Colors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let d = self.desk.read(cx);
        let mut sheet = self.sheet(c, cx).w(px(WIDE)).child(
            row()
                .h(px(ROW + 2.))
                .flex_none()
                .px(px(9.))
                .mb(px(3.))
                .rounded(px(7.))
                .bg(c.selection)
                .overflow_hidden()
                .whitespace_nowrap()
                .child(d.query.clone())
                .child(div().w(px(1.5)).h(px(15.)).bg(c.accent))
                .when(d.query.is_empty(), |r| {
                    r.child(div().pl(px(3.)).text_color(c.muted).child(ui().search.as_str()))
                }),
        );
        if d.query.is_empty() {
            let own = menu.entries.iter().filter_map(|e| match e {
                Entry::App(node) => Some(node),
                _ => None,
            });
            return sheet.children(self.exported(id, own.collect(), &[], c, cx));
        }
        for (i, found) in search(&menus(d), &d.query).into_iter().enumerate() {
            let hot = d.pick == i;
            let run = found.run.clone();
            sheet = sheet.child(
                row()
                    .w_full()
                    .h(px(ROW))
                    .flex_none()
                    .px(px(11.))
                    .rounded(px(7.))
                    .justify_between()
                    .gap(px(12.))
                    .whitespace_nowrap()
                    .when(hot, |r| r.bg(c.accent).text_color(rgb(BLUE_TEXT)))
                    .on_mouse_move(cx.listener(move |v, _, _, cx| {
                        v.desk.update(cx, |d, cx| {
                            if d.pick != i {
                                d.pick = i;
                                cx.notify();
                            }
                        })
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            v.desk.update(cx, |d, cx| d.run(run.clone(), cx))
                        }),
                    )
                    .child(div().flex_none().child(found.label))
                    .child(
                        div()
                            .truncate()
                            .when(!hot, |p| p.text_color(c.muted))
                            .child(found.place),
                    ),
            );
        }
        sheet
    }
    fn menu(&self, id: usize, menu: &Menu, c: &settings::Colors, cx: &Context<Self>) -> Div {
        if menu.help {
            let sheet = self.help(id, menu, c, cx).left_0();
            return div().absolute().top_0().left_0().child(sheet);
        }
        let exported: Vec<_> = menu
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::App(node) => Some(node),
                _ => None,
            })
            .collect();
        if !exported.is_empty() {
            let rows = self.exported(id, exported, &[], c, cx);
            let sheet = self.sheet(c, cx).left_0().min_w(px(200.)).children(rows);
            return div().absolute().top_0().left_0().child(sheet);
        }
        let mut sheet = self.sheet(c, cx).left_0().min_w(px(200.));
        for (i, entry) in menu.entries.iter().enumerate() {
            sheet = match entry {
                Entry::Line => sheet.child(line(c)),
                Entry::App(_) => sheet,
                Entry::Item(label, keys, run) => {
                    let run = run.clone();
                    let hot = self.hot == Some((id, i));
                    sheet.child(
                        self.choice((id, i), c, cx, move |d, cx| d.run(run.clone(), cx))
                            .justify_between()
                            .gap(px(28.))
                            .whitespace_nowrap()
                            .child(label.clone())
                            .child(div().when(!hot, |k| k.text_color(c.muted)).child(*keys)),
                    )
                }
            };
        }
        // A plain wrapper keeps the sheet's own stacking independent of the title.
        div().absolute().top_0().left_0().child(sheet)
    }
    fn wifi(&self, d: &Desk, c: &settings::Colors, cx: &Context<Self>) -> Stateful<Div> {
        let on = d.wifi.radio;
        let mut head = row()
            .h(px(30.))
            .px(px(11.))
            .justify_between()
            .child(strong().child("Wi-Fi"));
        if let Some(on) = on {
            head = head.child(
                row()
                    .id("radio")
                    .w(px(38.))
                    .h(px(22.))
                    .p(px(2.))
                    .rounded_full()
                    .bg(if on { c.accent } else { c.selection })
                    .when(on, |s| s.justify_end())
                    .child(
                        div()
                            .w(px(22.))
                            .h(px(18.))
                            .rounded_full()
                            .bg(white())
                            .shadow_sm(),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.desk.update(cx, |d, cx| d.toggle_radio(!on, cx))
                    })),
            );
        }
        let mut sheet = self.sheet(c, cx).w(px(WIDE)).child(head);
        if on.is_none() && !d.wifi_busy {
            sheet = sheet.child(note(&ui().no_adapter, c));
        }
        if d.network == network::Network::Wired {
            sheet = sheet.child(line(c)).child(
                row()
                    .h(px(30.))
                    .px(px(11.))
                    .gap(px(9.))
                    .child(badge(network::WIRED, true, c))
                    .child(div().flex_1().child("Ethernet"))
                    .child(div().text_color(c.muted).child(ui().connected.as_str())),
            );
        }
        let wireless = || {
            d.wifi
                .choices
                .iter()
                .filter(|n| n.auth != network::Auth::Wired)
        };
        let groups = [
            (&ui().known_networks, true, 5),
            (&ui().other_networks, false, 7),
        ];
        for (title, known, limit) in groups {
            let wait = d.wifi_busy && !known;
            let mut rows = wireless()
                .filter(|n| (n.known || n.active) == known)
                .take(limit)
                .enumerate()
                .peekable();
            if on != Some(true) || (rows.peek().is_none() && !wait) {
                continue;
            }
            sheet = sheet.child(line(c)).child(
                row()
                    .h(px(22.))
                    .px(px(11.))
                    .justify_between()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(strong().child(title.as_str()))
                    .when(wait, |r| r.child(ui().searching.as_str())),
            );
            for (i, n) in rows {
                let at = (NETWORK, i + if known { 0 } else { 20 });
                let hot = self.hot == Some(at);
                let target = n.clone();
                sheet = sheet.child(
                    self.choice(at, c, cx, move |d, cx| d.join(target.clone(), cx))
                        .h(px(30.))
                        .gap(px(9.))
                        .child(badge(network::bars(n.strength), n.active, c))
                        .child(div().flex_1().truncate().child(n.name.clone()))
                        .when(n.auth != network::Auth::Open, |r| {
                            let color = if hot { rgb(BLUE_TEXT) } else { c.muted };
                            r.child(glyph(network::LOCK, 13., 13., color))
                        }),
                );
            }
        }
        sheet.child(line(c)).child(
            self.choice((NETWORK, 40), c, cx, |d, cx| {
                d.run(Run::Do(Action::Network), cx)
            })
            .child(ui().wifi_settings.as_str()),
        )
    }
    fn sound(
        &self,
        s: &status::Sound,
        left: f32,
        c: &settings::Colors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        const INSET: f32 = 16.;
        let track = WIDE - 2. * INSET;
        let level = f32::from(if s.muted { 0 } else { s.level }) / 100.;
        let set = move |v: &mut Self, x: Pixels, cx: &mut Context<Self>| {
            let part = ((f32::from(x) - left - INSET) / track).clamp(0., 1.);
            let level = (part * 100.).round() as u8;
            v.desk.update(cx, |d, cx| {
                let next = Some(status::Sound {
                    level,
                    muted: level == 0,
                });
                if d.sound != next {
                    d.sound = next;
                    d.apply_sound(cx);
                    cx.notify();
                }
            });
        };
        let knob = 20.;
        self.sheet(c, cx)
            .w(px(WIDE))
            .child(
                row()
                    .h(px(28.))
                    .px(px(11.))
                    .child(strong().child(ui().sound.as_str())),
            )
            .child(
                row()
                    .relative()
                    .h(px(30.))
                    .mb(px(4.))
                    .mx(px(INSET - PAD - 1.))
                    .child(div().w_full().h(px(6.)).rounded_full().bg(c.selection))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(12.))
                            .h(px(6.))
                            .w(px(knob / 2. + (track - knob) * level))
                            .rounded_full()
                            .bg(c.accent),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(7.))
                            .left(px((track - knob) * level))
                            .w(px(knob))
                            .h(px(16.))
                            .rounded_full()
                            .bg(white())
                            .border_1()
                            .border_color(rgba(0x00000018))
                            .shadow_sm(),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            set(v, e.position.x, cx)
                        }),
                    )
                    .on_mouse_move(cx.listener(move |v, e: &MouseMoveEvent, _, cx| {
                        if e.dragging() {
                            set(v, e.position.x, cx)
                        }
                    })),
            )
    }
    /// The same list as fast user switching on macOS. A check marks who has a session.
    fn users(&self, d: &Desk, c: &settings::Colors, cx: &Context<Self>) -> Stateful<Div> {
        let me = accounts::me();
        let mut sheet = self.sheet(c, cx).w(px(260.));
        for (i, account) in d.people.iter().enumerate() {
            let (uid, on) = (account.uid, d.inside.contains(&account.uid));
            let person = self
                .choice((USERS, i), c, cx, move |d, cx| {
                    d.set_menu(None, cx);
                    if uid != me {
                        Desk::switch_user(Some(uid), cx);
                    }
                })
                .h(px(34.))
                .gap(px(9.))
                .child(accounts::avatar(account, 24.))
                .child(div().flex_1().truncate().child(account.full.clone()))
                .when(on, |r| r.child("✓"));
            sheet = sheet.child(person);
        }
        let end = d.people.len();
        sheet.child(line(c)).child(
            self.choice((USERS, end), c, cx, |d, cx| {
                d.set_menu(None, cx);
                Desk::switch_user(None, cx);
            })
            .child(ui().login_window.as_str()),
        )
    }
    fn battery(
        &self,
        b: &status::Battery,
        c: &settings::Colors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let source = if b.adapter {
            &ui().on_adapter
        } else {
            &ui().on_battery
        };
        self.sheet(c, cx)
            .w(px(260.))
            .child(
                row()
                    .h(px(28.))
                    .px(px(11.))
                    .justify_between()
                    .child(strong().child(ui().battery.as_str()))
                    .child(div().text_color(c.muted).child(format!("{}%", b.level))),
            )
            .child(note(source, c))
            .when(b.charging, |s| s.child(note(&ui().charging, c)))
    }
}
fn line(c: &settings::Colors) -> Div {
    row()
        .h(px(LINE))
        .flex_none()
        .px(px(11.))
        .child(div().h(px(1.)).w_full().bg(c.line))
}
fn note(text: &'static str, c: &settings::Colors) -> Div {
    row().h(px(ROW)).px(px(11.)).text_color(c.muted).child(text)
}
fn badge(icon: &'static [u8], active: bool, c: &settings::Colors) -> Div {
    row()
        .justify_center()
        .flex_none()
        .size(px(24.))
        .rounded_full()
        .bg(if active { c.accent } else { c.selection })
        .child(glyph(
            icon,
            14.,
            14.,
            if active { rgb(0xffffff) } else { c.ink },
        ))
}

fn media_hud(kind: media::Kind, level: u8) -> impl IntoElement {
    use media::Kind;
    const SUN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="black" stroke-width="1.8" stroke-linecap="round" fill="none"><circle cx="12" cy="12" r="5"/><path d="M12 1v3m0 16v3M1 12h3m16 0h3M4 4l2.2 2.2m11.6 11.6L20 20M4 20l2.2-2.2M17.8 6.2L20 4"/></svg>"#;
    const KEYS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="black" stroke-width="1.7" stroke-linecap="round" fill="none"><rect x="1" y="10" width="22" height="11" rx="2"/><path d="M12 2v4M5 4l2 3m12-3-2 3M5 14h1m3 0h1m4 0h1m3 0h1M7 17.5h10"/></svg>"#;
    let icon = match kind {
        Kind::Display => SUN,
        Kind::Keyboard => KEYS,
        _ => speaker_icon(&status::Sound {
            level,
            muted: kind == Kind::Muted,
        }),
    };
    let fill = if kind == Kind::Muted { 0 } else { level };
    div()
        .absolute()
        .top(px(BAR + 9.))
        .w_full()
        .flex()
        .justify_center()
        .child(
            row()
                .h(px(44.))
                .px(px(16.))
                .gap(px(12.))
                .rounded_full()
                .bg(rgba(0x202027e8))
                .border_1()
                .border_color(rgba(0xffffff40))
                .shadow_md()
                .child(glyph(icon, 20., 20., rgb(0xffffff)))
                .child(
                    div()
                        .w(px(156.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(rgba(0xffffff48))
                        .child(
                            div()
                                .h_full()
                                .w(px(1.56 * f32::from(fill)))
                                .rounded_full()
                                .bg(rgb(0xffffff)),
                        ),
                ),
        )
}

impl Render for MenuBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let d = self.desk.read(cx);
        let display = window
            .display(cx)
            .map_or(800., |m| f32::from(m.bounds().size.height));
        let list = menus(d);
        let open = d.menu.filter(|&i| {
            i < list.len()
                || match i {
                    NETWORK => d.role == Role::Panel,
                    SOUND => d.sound.is_some(),
                    BATTERY => d.battery.is_some(),
                    USERS => !d.people.is_empty(),
                    _ => i == notifications::MENU,
                }
        });
        // Every menu of one app shares a surface size, so sliding never resizes it.
        let height = if d.cycle.is_some() {
            display * 0.5 + 86.
        } else {
            match open {
                None if d.media.hud.is_some() => BAR + 74.,
                None => BAR,
                Some(notifications::MENU) => display.clamp(160., 720.),
                Some(NETWORK | SOUND | BATTERY | USERS) => display.clamp(160., 620.),
                Some(i) if list.get(i).is_some_and(|m| m.help) => display.clamp(160., 900.),
                Some(i) if list[i].entries.iter().any(|e| matches!(e, Entry::App(_))) => {
                    // Submenus can be taller than the menu they come from.
                    display.clamp(160., 900.)
                }
                Some(_) => BAR + 40. + list.iter().map(Menu::height).fold(0., f32::max),
            }
        };
        if window.viewport_size().height != px(height) {
            window.resize(size(window.viewport_size().width, px(height)))
        }
        let hud = d.media.hud.filter(|_| open.is_none() && d.cycle.is_none());
        let input = [Bounds::new(
            point(px(0.), px(0.)),
            size(window.viewport_size().width, px(BAR)),
        )];
        window.set_input_region(hud.map(|_| input.as_slice()));
        let c = d.prefs.colors(window);
        let ink = rgb(if d.light == Some(true) {
            0xffffff
        } else {
            0x161618
        });
        let mut bar = row()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(BAR))
            .pl(px(10.))
            .pr(px(11.))
            .text_size(px(13.))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            // Without a sampled wallpaper, a plain background keeps the text readable.
            .when(d.light.is_none(), |b| b.bg(rgba(0xfffcfff0)));
        for (i, menu) in list.iter().enumerate() {
            let cell = self.cell(i, open, ink, cx).px(px(10.));
            let cell = if i == 0 {
                cell.px(px(9.)).child(glyph(LOGO, 16., 16., ink))
            } else {
                cell.when(i == 1, |b| b.font_weight(FontWeight::BOLD))
                    .child(menu.title.clone())
            };
            bar = bar.child(cell.when(open == Some(i), |b| b.child(self.menu(i, menu, &c, cx))));
        }
        bar = bar.child(div().flex_1().h_full());
        let status = |id: usize, icon: AnyElement| {
            let spots = self.spots.clone();
            self.cell(id, open, ink, cx).px(px(10.)).child(icon).child(
                canvas(
                    move |b, _, _| spots[id - NETWORK].set(f32::from(b.origin.x)),
                    |_, _, _, _| (),
                )
                .absolute()
                .left_0()
                .size_full(),
            )
        };
        if let Some(s) = &d.sound {
            bar = bar.child(status(
                SOUND,
                glyph(speaker_icon(s), 19., 16., ink).into_any_element(),
            ));
        }
        if let Some(b) = &d.battery {
            bar = bar.child(status(BATTERY, battery_icon(b, ink).into_any_element()));
        }
        if d.role == Role::Panel {
            bar = bar.child(status(
                NETWORK,
                glyph(d.network.symbol(), 17., 17., ink).into_any_element(),
            ));
        }
        if !d.people.is_empty() {
            bar = bar.child(status(
                USERS,
                glyph(settings::users::SYMBOL, 17., 17., ink).into_any_element(),
            ));
        }
        let (date, time) = clock(Local::now(), d.prefs.day, d.prefs.date);
        bar = bar.child(
            self.cell(notifications::MENU, open, ink, cx)
                .px(px(11.))
                .gap(px(9.))
                .when(d.center.unread, |b| {
                    b.child(div().rounded_full().size(px(6.)).bg(rgb(0xff9f0a)))
                })
                .when(!date.is_empty(), |b| b.child(date))
                .child(time),
        );
        let mut root = base();
        if open.is_some() {
            let desk = self.desk.clone();
            root = root.child(
                div()
                    .absolute()
                    .size_full()
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        desk.update(cx, |d, cx| d.set_menu(None, cx))
                    }),
            );
        }
        root = root.child(bar);
        if let Some((kind, level)) = hud {
            return root.child(media_hud(kind, level));
        }
        if let Some((index, apps)) = &d.cycle {
            return root.child(session::switcher(*index, apps));
        }
        let Some(id) = open.filter(|&i| i >= NETWORK) else {
            return root;
        };
        if id == notifications::MENU {
            return root.child(notifications::view(&self.desk, &d.center, height));
        }
        let wide = if matches!(id, BATTERY | USERS) { 260. } else { WIDE };
        let edge = f32::from(window.viewport_size().width) - wide - 8.;
        let left = self.spots[id - NETWORK].get().min(edge).max(8.);
        let sheet = match id {
            NETWORK => self.wifi(d, &c, cx),
            USERS => self.users(d, &c, cx),
            SOUND => self.sound(d.sound.as_ref().unwrap(), left, &c, cx),
            _ => self.battery(d.battery.as_ref().unwrap(), &c, cx),
        };
        root.child(sheet.left(px(left)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    #[::core::prelude::v1::test]
    fn front_window_owners() {
        assert_eq!(owners("finder", "-"), ["org.luma.Finder"]);
        assert_eq!(owners("other", "firefox"), ["firefox"]);
        assert_eq!(owners("terminal", "-").len(), 2);
        for front in ["", "-", "org.luma.About", "org.luma.Alert"] {
            assert!(owners("other", front).is_empty());
        }
    }
    #[::core::prelude::v1::test]
    fn help_search() {
        let sub = appmenu::Node {
            label: "Export".into(),
            keys: String::new(),
            enabled: true,
            checked: false,
            kind: appmenu::Kind::Sub {
                id: 1,
                rows: vec![appmenu::Node {
                    label: "Página como PDF".into(),
                    keys: String::new(),
                    enabled: true,
                    checked: false,
                    kind: appmenu::Kind::Click(appmenu::Click::Dbus(2)),
                }],
            },
        };
        let list = [
            Menu::new("", vec![item("pagina", "", Run::Front("x"))]),
            Menu::new("File", vec![Entry::App(sub)]),
        ];
        let found = search(&list, "pagina pdf");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].place, "File › Export");
        assert!(search(&list, " ").is_empty());
    }
    #[::core::prelude::v1::test]
    fn update_note() {
        assert_eq!(waiting("/nonexistent", "/"), None);
        assert_eq!(waiting("/", "/nonexistent"), Some(false));
        assert_eq!(waiting("/", "/"), Some(true));
    }
    #[::core::prelude::v1::test]
    fn clock_parts() {
        let now = Local.with_ymd_and_hms(2027, 1, 1, 16, 5, 0).unwrap();
        let (date, time) = clock(now, true, true);
        if locale::language() == "en" {
            assert_eq!((date.as_str(), time.as_str()), ("Fri Jan 1", "4:05 PM"));
        } else {
            assert_eq!((date.as_str(), time.as_str()), ("vie 1 Ene", "16:05"));
        }
        assert_eq!(clock(now, false, false).0, "");
    }
    #[::core::prelude::v1::test]
    fn speaker_levels() {
        let icon = |level, muted| speaker_icon(&status::Sound { level, muted }).len();
        assert_eq!(icon(80, true), SILENT.len());
        assert_eq!(icon(0, false), SILENT.len());
        assert_eq!(icon(100, false), LOUD.len());
    }
}
