//! On-demand GPUI application. Only the preferences used by the panel stay resident.
use super::*;
#[path = "appearance.rs"]
mod appearance;
#[path = "displays.rs"]
mod displays;
#[path = "lockscreen.rs"]
pub mod lockscreen;
#[path = "mouse.rs"]
mod mouse;
#[path = "screensaver.rs"]
pub mod screensaver;
#[path = "trackpad.rs"]
mod trackpad;
#[path = "updates.rs"]
mod updates;
pub use appearance::{Colors, Theme};
#[path = "users.rs"]
pub mod users;

use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};
const UPDATE_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 9a8.5 8.5 0 1 0 0 6 M20 4v5h-5 M12 16V8m-3 3 3-3 3 3"/></svg>"#;
const BLUE: u32 = 0x0878ea;
const MONITOR:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><rect x="2" y="4" width="20" height="14" rx="3"/><path d="M7 14h10M9 21h6"/></svg>"#;
const BAR:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><rect x="2" y="4" width="20" height="16" rx="3"/><path d="M2 10h20M14 7h4"/></svg>"#;
const SEARCH:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.4" stroke-linecap="round"><circle cx="10" cy="10" r="7"/><path d="m15 15 6 6"/></svg>"#;
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub enum DockSize {
    Small,
    #[default]
    Medium,
    Large,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Preferences {
    pub theme: Theme,
    pub tint: u8,
    pub accent: u8,
    pub edge: Edge,
    pub magnify: bool,
    pub peak: u8,
    pub autohide: bool,
    pub bounce: bool,
    pub indicators: bool,
    pub custom_size: Option<u8>,
    pub dock: DockSize,
    pub date: bool,
    pub day: bool,
    pub reduce_motion: bool,
}
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
pub enum Edge {
    Left,
    #[default]
    Bottom,
    Right,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Theme::Light,
            tint: 50,
            accent: 0,
            edge: Edge::Bottom,
            magnify: true,
            peak: 96,
            autohide: false,
            bounce: true,
            indicators: true,
            custom_size: None,
            dock: DockSize::Medium,
            date: true,
            day: true,
            reduce_motion: false,
        }
    }
}
impl Preferences {
    pub fn pixels(&self) -> f32 {
        if let Some(size) = self.custom_size {
            return size.clamp(32, 72) as f32;
        }
        match self.dock {
            DockSize::Small => 35.,
            DockSize::Medium => 54.,
            DockSize::Large => 66.,
        }
    }
    pub(super) fn path() -> io::Result<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .ok_or(io::ErrorKind::NotFound)?;
        Ok(base.join("luma/settings.toml"))
    }
    pub fn load() -> Self {
        Self::path()
            .ok()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }
    fn save(&self) -> io::Result<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let data = toml::to_string(self).map_err(io::Error::other)?;
        fs::write(&tmp, data)?;
        fs::rename(tmp, path)
    }
}
pub(super) struct Settings {
    pub(super) picker: wallpaper::Picker,
    displays: displays::Page,
    pointing: trackpad::Page,
    focus: FocusHandle,
    page: usize,
    history: Vec<usize>,
    position: usize,
    colors: Colors,
    tint_drag: Option<u8>,
    query: String,
    searching: bool,
    prefs: Preferences,
    adjusting: Option<(bool, u8)>,
    failed: bool,
    net: network::Snapshot,
    pending: Option<network::Choice>,
    busy: bool,
    password: String,
    updates: updates::State,
    net_message: Option<&'static str>,
    users: users::Users,
    lock: lockscreen::Page,
    saver: saver_rules::SaverRules,
}
pub fn run(flag: &str) {
    let network = flag == "--settings-network";
    let update = flag == "--settings-update";
    let args = if update {
        vec!["update".into()]
    } else if network {
        vec!["network".into()]
    } else {
        vec![]
    };
    let owner = match luma_app::activate("org.luma.Settings", &args) {
        Ok(Some(owner)) => owner,
        Ok(None) => return,
        Err(e) => {
            eprintln!("Settings: {e}");
            return;
        }
    };
    gpui_platform::application().run(move |cx: &mut App| {
        finish_startup(cx);
        owner.listen(cx, |args, cx| {
            if let Some(h) = cx.windows().first().and_then(|h| h.downcast::<Settings>()) {
                let _ = h.update(cx, |s, w, cx| {
                    if let Some(section @ ("network" | "update")) = args.first().and_then(|arg| arg.to_str())
                        && s.pending.is_none()
                        && !s.users.modal()
                    {
                        s.query.clear();
                        s.searching = false;
                        s.select(
                            if section == "network" {
                                2
                            } else {
                                Settings::update_page()
                            },
                            cx,
                        );
                    }
                    w.activate_window();
                });
            }
        });
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(
            WindowOptions {
                app_id: Some("org.luma.Settings".into()),
                titlebar: None,
                window_background: WindowBackgroundAppearance::Transparent,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(
                        px(surfaces::WIDTH as f32),
                        px(surfaces::settings_height(
                            cx.primary_display()
                                .map(|d| f32::from(d.bounds().size.height) as i32)
                                .unwrap_or(888),
                        ) as f32),
                    ),
                    cx,
                ))),
                ..Default::default()
            },
            move |w, cx| {
                w.set_window_title(&ui().settings);
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    w.focus(&focus, cx);
                    let prefs = Preferences::load();
                    let page = if update {
                        Settings::update_page()
                    } else if network {
                        2
                    } else {
                        appearance::PAGE
                    };
                    let mut view = Settings {
                        picker: wallpaper::Picker::default(),
                        displays: Default::default(),
                        pointing: Default::default(),
                        focus,
                        page,
                        history: vec![page],
                        position: 0,
                        colors: prefs.colors(w),
                        tint_drag: None,
                        query: String::new(),
                        searching: false,
                        prefs,
                        adjusting: None,
                        failed: false,
                        net: Default::default(),
                        pending: None,
                        busy: false,
                        password: String::new(),
                        updates: Default::default(),
                        net_message: None,
                        users: Default::default(),
                        lock: lockscreen::Page::load(),
                        saver: saver_rules::SaverRules::load(),
                    };
                    view.users.load();
                    // Only the elected owner may replace a stale section endpoint.
                    if let Some(control) = std::env::var_os("LUMA_CONTROL")
                        && let Some(dir) = std::path::Path::new(&control).parent()
                    {
                        let _ = std::fs::remove_file(dir.join("luma-settings"));
                    }
                    if let Some(control) = std::env::var_os("LUMA_CONTROL")
                        && let Some(dir) = std::path::Path::new(&control).parent()
                        && let Ok(socket) =
                            std::os::unix::net::UnixDatagram::bind(dir.join("luma-settings"))
                    {
                        session::listen_on::<Settings>(socket, cx, |s, msg, cx| {
                            if msg == "network" && s.pending.is_none() {
                                s.query.clear();
                                s.searching = false;
                                s.select(2, cx);
                            }
                            match msg {
                                "displays" => s.load_displays(cx),
                                "display-failed" => s.display_failed(cx),
                                "input" => s.load_input(cx),
                                _ => (),
                            }
                        });
                    }
                    view.load_displays(cx);
                    view.load_input(cx);
                    if update {
                        view.read_updates(cx);
                    }
                    if network {
                        view.refresh(false, cx);
                    }
                    view
                })
            },
        )
        .detach_and_log_err(cx);
    });
}
impl Settings {
    fn group(&self) -> Div {
        div()
            .w_full()
            .rounded(px(12.))
            .bg(self.colors.card)
            .px(px(11.))
    }
}
fn line(title: &'static str) -> Div {
    row().h(px(54.)).w_full().justify_between().child(title)
}
impl Settings {
    fn refresh(&mut self, scan: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.net_message = Some(&ui().loading);
        cx.notify();
        cx.spawn(async move |view, cx| {
            let data = cx
                .background_executor()
                .spawn(async move { network::Snapshot::read(scan) })
                .await;
            let _ = view.update(cx, |s, cx| {
                s.net = data;
                s.busy = false;
                s.net_message = None;
                if s.pending.is_none()
                    && let Some(target) = s.net.take_request()
                {
                    s.searching = false;
                    s.pending = Some(target);
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn cancel_join(&mut self) {
        self.pending = None;
        self.password.clear();
    }
    fn join(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(target) = self.pending.take() else {
            return;
        };
        let password = std::mem::take(&mut self.password);
        self.busy = true;
        self.net_message = Some(&ui().net_busy);
        cx.notify();
        cx.spawn(async move |view, cx| {
            let (ok, data) = cx
                .background_executor()
                .spawn(async move {
                    let ok = target.connect(&password);
                    drop(password);
                    (ok, network::Snapshot::read(false))
                })
                .await;
            window_command(
                if ok {
                    "network-connected"
                } else {
                    "network-failed"
                },
                "",
            );
            let _ = view.update(cx, |s, cx| {
                s.net = data;
                s.busy = false;
                s.net_message = Some(if ok { &ui().connected } else { &ui().net_error });
                cx.notify()
            });
        })
        .detach()
    }
    fn network_view(&self, cx: &Context<Self>) -> Div {
        use network::Auth;
        let local = std::env::var_os("LUMA_DIRECT").is_some();
        let mut view = div().flex().flex_col().gap(px(10.));
        if let Some(ap) = &self.pending {
            let mut card = self
                .group()
                .py(px(18.))
                .child(strong().truncate().child(ap.name.clone()));
            if ap.auth == Auth::Personal {
                let text = if self.password.is_empty() {
                    ui().wifi_password.clone()
                } else {
                    "•".repeat(self.password.chars().count())
                };
                card = card.child(
                    div()
                        .mt(px(16.))
                        .p(px(9.))
                        .rounded(px(8.))
                        .border_2()
                        .border_color(rgb(BLUE))
                        .text_color(self.colors.muted)
                        .truncate()
                        .child(text),
                );
            } else if ap.auth == Auth::Open {
                card = card.child(
                    div()
                        .mt(px(10.))
                        .text_color(self.colors.muted)
                        .child(ui().net_open.as_str()),
                );
            }
            return view.child(
                card.child(
                    row()
                        .mt(px(18.))
                        .justify_end()
                        .gap(px(18.))
                        .child(
                            div()
                                .id("cancel")
                                .cursor_pointer()
                                .child(ui().net_cancel.as_str())
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.cancel_join();
                                    cx.notify()
                                })),
                        )
                        .child(
                            div()
                                .id("join")
                                .cursor_pointer()
                                .bg(rgb(BLUE))
                                .text_color(white())
                                .px(px(14.))
                                .py(px(5.))
                                .rounded(px(7.))
                                .child(ui().join.as_str())
                                .on_click(cx.listener(|s, _, _, cx| s.join(cx))),
                        ),
                ),
            );
        }
        view = view.child(
            row()
                .justify_between()
                .child(strong().child(ui().nearby.as_str()))
                .child(
                    div()
                        .id("scan")
                        .text_color(rgb(if self.busy { MUTED } else { BLUE }))
                        .cursor_pointer()
                        .child(ui().refresh.as_str())
                        .on_click(cx.listener(|s, _, _, cx| s.refresh(true, cx))),
                ),
        );
        let mut rows = self
            .group()
            .id("networks")
            .max_h(px(344.))
            .overflow_y_scroll();
        let mut wifi = false;
        for (i, ap) in self.net.choices.iter().enumerate() {
            let wired = ap.auth == Auth::Wired;
            wifi |= !wired;
            let status = if ap.active {
                &ui().connected
            } else if !ap.available {
                &ui().offline
            } else if ap.auth == Auth::Unsupported {
                &ui().net_other
            } else if local {
                &ui().join
            } else {
                &ui().net_ready
            };
            let meta = if wired {
                String::new()
            } else {
                format!(
                    "{}  ·  {}%",
                    if ap.auth == Auth::Open {
                        &ui().net_open
                    } else {
                        &ap.security
                    },
                    ap.strength
                )
            };
            rows = rows.child(
                row()
                    .id(("access", i))
                    .h(px(48.))
                    .gap(px(11.))
                    .border_b_1()
                    .border_color(rgb(0xeeeeF4))
                    .child(
                        svg()
                            .data(if wired { network::WIRED } else { network::WIFI })
                            .size(px(20.))
                            .text_color(rgb(if ap.active { BLUE } else { MUTED })),
                    )
                    .child(div().flex_1().truncate().child(ap.name.clone()))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(self.colors.muted)
                            .child(meta),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(if ap.active {
                                0x15723e
                            } else if ap.can_join() && local {
                                BLUE
                            } else {
                                MUTED
                            }))
                            .child(status.as_str()),
                    )
                    .when(ap.can_join() && local && !self.busy, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.bg(rgb(0xf3f7ff)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if !s.busy {
                                    s.searching = false;
                                    s.pending = s.net.choices.get(i).cloned();
                                    cx.notify()
                                }
                            }))
                    }),
            );
        }
        if !wifi && !self.busy && !self.net.error {
            rows = rows.child(line(&ui().wifi_none))
        }
        let msg = self.net_message.unwrap_or(if self.net.error {
            &ui().unknown
        } else if local {
            &ui().snapshot
        } else {
            &ui().net_local
        });
        view.child(rows).child(
            div()
                .text_size(px(13.))
                .text_color(self.colors.muted)
                .child(msg),
        )
    }
    fn save(&mut self, update: impl FnOnce(&mut Preferences), cx: &mut Context<Self>) {
        let mut next = self.prefs.clone();
        update(&mut next);
        self.failed = next.save().is_err();
        if !self.failed {
            self.prefs = next;
            window_command("preferences", "");
        }
        cx.notify();
    }
    fn categories() -> [&'static str; 12] {
        [
            &ui().desktop_dock,
            &ui().menu_bar,
            &ui().network,
            &ui().wallpaper,
            &ui().appearance,
            &ui().displays,
            &ui().trackpad,
            &ui().mouse,
            &ui().users.title,
            &ui().lock.title,
            &ui().saver.title,
            ui().software_update.trim_end_matches('…'),
        ]
    }
    fn update_page() -> usize {
        Self::categories().len() - 1
    }
    /// Pages about a device are only listed while there is one.
    fn present(&self, i: usize) -> bool {
        match i {
            page if page == Self::update_page() => self.updates.available,
            trackpad::PAGE => self.pointing.trackpad,
            mouse::PAGE => self.pointing.mouse,
            _ => true,
        }
    }
    fn matches(&self, i: usize) -> bool {
        let q = self.query.to_lowercase();
        let terms: [&str; 3] = match i {
            page if page == Self::update_page() => [&ui().update_check, &ui().update_ready, "Luma"],
            0 => [&ui().dock_size, &ui().reduce_motion, &ui().desktop_dock],
            1 => [&ui().clock, &ui().date, &ui().day],
            appearance::PAGE => [&ui().theme, &ui().glass_label, &ui().color],
            displays::PAGE => [&ui().resolution, &ui().refresh_rate, &ui().arrange_displays],
            trackpad::PAGE => [
                &ui().tap_to_click,
                &ui().natural_scrolling,
                &ui().swipe_desktops,
            ],
            mouse::PAGE => [
                &ui().tracking_speed,
                &ui().natural_scrolling,
                &ui().secondary_click,
            ],
            screensaver::PAGE => ["Fluir", &ui().saver.speed, &ui().saver.intensity],
            wallpaper::PAGE => [&ui().magnolia, &ui().eclipse, &ui().indigo],
            users::PAGE => [
                &ui().users.password,
                &ui().users.auto,
                &ui().users.administrator,
            ],
            lockscreen::PAGE => [
                &ui().lock.password,
                &ui().lock.message,
                &ui().lock_screen,
            ],
            _ => ["Wi-Fi", "Ethernet", &ui().status],
        };
        if !q.is_empty() && !self.present(i) {
            return false;
        }
        Self::categories()[i].to_lowercase().contains(&q)
            || terms.iter().any(|s| s.to_lowercase().contains(&q))
    }
    fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        if i != self.page {
            self.history.truncate(self.position + 1);
            if self.history.len() >= 32 {
                self.history.remove(0);
            }
            self.history.push(i);
            self.position = self.history.len() - 1;
        }
        self.show(i, cx)
    }
    fn travel(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(n) = self
            .position
            .checked_add_signed(if forward { 1 } else { -1 })
            .filter(|&n| n < self.history.len())
        {
            self.position = n;
            self.query.clear();
            self.searching = false;
            self.show(self.history[n], cx);
        }
    }
    fn show(&mut self, i: usize, cx: &mut Context<Self>) {
        self.cancel_join();
        self.users.load();
        self.lock = lockscreen::Page::load();
        self.updates.cancel();
        self.page = i;
        if i == Self::update_page() {
            self.read_updates(cx);
        }
        if matches!(i, wallpaper::PAGE | screensaver::PAGE) {
            self.load_gallery(cx);
        }
        if i == 2 {
            self.refresh(false, cx)
        }
        cx.notify();
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if self.users.modal() {
            self.users_key(e, cx);
            return;
        }
        if self.update_key(k, cx) {
            return;
        }
        if let Some(ap) = &self.pending {
            match k.key.as_str() {
                "escape" => self.cancel_join(),
                "enter" => self.join(cx),
                "backspace" => {
                    self.password.pop();
                }
                "w" | "q" if k.modifiers.platform => w.remove_window(),
                _ if ap.auth == network::Auth::Personal
                    && !k.modifiers.platform
                    && !k.modifiers.control =>
                {
                    let text = if k.key == "space" {
                        " "
                    } else {
                        k.key_char.as_deref().unwrap_or("")
                    };
                    if self.password.len() + text.len() <= 64 && !text.chars().any(char::is_control)
                    {
                        self.password.push_str(text)
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }
        if self.page == lockscreen::PAGE && !self.searching && self.lock_key(k, cx) {
            return;
        }
        if k.modifiers.platform {
            match k.key.as_str() {
                "[" => self.travel(false, cx),
                "]" => self.travel(true, cx),
                "f" => {
                    self.searching = true;
                    cx.notify()
                }
                "w" | "q" => w.remove_window(),
                _ => {}
            }
            return;
        }
        if k.modifiers.control || k.modifiers.alt {
            return;
        }
        if !self.searching {
            if self.page == displays::PAGE && self.display_key(&k.key, cx) {
                return;
            }
            if self.page == screensaver::PAGE
                && !e.is_held
                && matches!(k.key.as_str(), "enter" | "space")
            {
                self.preview_saver(cx);
                return;
            }
            if self.page == wallpaper::PAGE {
                self.gallery_key(&k.key, cx);
            }
            return;
        }
        match k.key.as_str() {
            "escape" => {
                self.query.clear();
                self.searching = false;
            }
            "enter" => self.searching = false,
            "backspace" => {
                self.query.pop();
            }
            "space" if self.query.len() < 48 => self.query.push(' '),
            _ => {
                if let Some(c) = &k.key_char {
                    if self.query.len() < 48 {
                        self.query.push_str(c)
                    }
                }
            }
        }
        if !self.matches(self.page) {
            if let Some(i) = (0..Self::categories().len()).find(|&i| self.matches(i)) {
                self.select(i, cx)
            }
        }
        cx.notify();
    }
    fn size_row(&self, peak: bool, cx: &Context<Self>) -> Div {
        let title = if peak { &ui().peak } else { &ui().dock_size };
        let n = self.prefs.pixels() as u8;
        let (min, max, current) = if peak {
            (n, 96, self.prefs.peak.clamp(n, 96))
        } else {
            (32, 72, n)
        };
        let current = self
            .adjusting
            .filter(|(p, _)| *p == peak)
            .map(|(_, v)| v)
            .unwrap_or(current);
        let mut slider = row().gap(px(0.));
        for step in 0..=32 {
            let value = min + (((max - min) as usize * step + 16) / 32) as u8;
            slider = slider.child(
                div()
                    .id((if peak { "peak" } else { "size" }, step))
                    .cursor_pointer()
                    .w(px(6.))
                    .h(px(25.))
                    .flex()
                    .items_center()
                    .child(div().h(px(5.)).w_full().bg(rgb(if value <= current {
                        BLUE
                    } else {
                        0xdcdce5
                    })))
                    .when(
                        step == ((current - min) as usize * 32 + (max - min) as usize / 2)
                            / (max - min) as usize,
                        |d| {
                            d.relative().child(
                                div()
                                    .absolute()
                                    .left(px(-6.))
                                    .size(px(18.))
                                    .rounded_full()
                                    .bg(white())
                                    .shadow_md()
                                    .border_1()
                                    .border_color(rgb(0xd9d9df)),
                            )
                        },
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, _, cx| {
                            s.adjusting = Some((peak, value));
                            cx.notify()
                        }),
                    )
                    .on_mouse_move(cx.listener(move |s, _, _, cx| {
                        if s.adjusting.is_some_and(|(p, v)| p == peak && v != value) {
                            s.adjusting = Some((peak, value));
                            cx.notify()
                        }
                    })),
            );
        }
        line(title).child(
            row()
                .gap(px(10.))
                .child(slider)
                .child(div().w(px(27.)).child(current.to_string())),
        )
    }
    fn toggle(
        &self,
        label: &'static str,
        field: fn(&mut Preferences) -> &mut bool,
        cx: &Context<Self>,
    ) -> Div {
        let on = *field(&mut self.prefs.clone());
        line(label).child(self.switch_control(
            label,
            on,
            move |s, cx| s.save(|p| *field(p) = !on, cx),
            cx,
        ))
    }
    fn switch_control(
        &self,
        label: &'static str,
        on: bool,
        toggle: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        row()
            .id(label)
            .w(px(38.))
            .h(px(23.))
            .p(px(2.))
            .rounded_full()
            .cursor_pointer()
            .bg(if on {
                self.colors.accent
            } else {
                rgb(0xc8c8cf)
            })
            .when(on, |s| s.justify_end())
            .child(div().size(px(19.)).rounded_full().bg(white()).shadow_sm())
            .on_click(cx.listener(move |s, _, _, cx| toggle(s, cx)))
    }
}
impl Render for Settings {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.colors = self.prefs.colors(w);
        let c = self.colors;
        let traffic = chrome::lights(w, None);
        let mut side = div()
            .w(px(surfaces::SETTINGS as f32))
            .flex_none()
            .h_full()
            .rounded_l(px(17.))
            .bg(c.side)
            .border_r_1()
            .border_color(c.line)
            .child(traffic)
            .child(
                row()
                    .id("search")
                    .mx(px(10.))
                    .mt(px(9.))
                    .mb(px(13.))
                    .px(px(8.))
                    .h(px(29.))
                    .rounded_full()
                    .gap(px(7.))
                    .bg(c.selection)
                    .border_1()
                    .border_color(if self.searching { c.accent } else { c.line })
                    .text_color(if self.query.is_empty() {
                        c.muted
                    } else {
                        c.ink
                    })
                    .child(icon(SEARCH, 16.))
                    .child(div().flex_1().truncate().child(if self.query.is_empty() {
                        ui().search.clone()
                    } else {
                        self.query.clone()
                    }))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.cancel_join();
                        s.searching = true;
                        cx.notify()
                    })),
            );
        if self.query.is_empty() {
            let me = self.users.me();
            side = side.child(
                row()
                    .id("account")
                    .mx(px(17.))
                    .mb(px(20.))
                    .gap(px(8.))
                    .cursor_pointer()
                    .children(me.map(|a| accounts::avatar(a, 38.)))
                    .child(
                        div()
                            .min_w_0()
                            .child(
                                strong()
                                    .truncate()
                                    .child(me.map_or("Luma Desktop".into(), |a| a.full.clone())),
                            )
                            .child(
                                div()
                                    .text_color(c.muted)
                                    .text_size(px(12.))
                                    .child(ui().local_account.as_str()),
                            ),
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.select(users::PAGE, cx))),
            );
        }
        for (i, glyph, color) in [
            (2, network::WIFI, 0x078dff),
            (Self::update_page(), UPDATE_ICON, 0x858994),
            (appearance::PAGE, appearance::SYMBOL, 0x151515),
            (0, MONITOR, 0x171719),
            (displays::PAGE, displays::SYMBOL, 0x1e8bfa),
            (1, BAR, 0x929298),
            (wallpaper::PAGE, wallpaper::SYMBOL, 0x05b7da),
            (screensaver::PAGE, screensaver::SYMBOL, 0x7551ce),
            (lockscreen::PAGE, lockscreen::SYMBOL, 0x1c1c1e),
            (users::PAGE, users::SYMBOL, 0x3f8cf4),
            (mouse::PAGE, mouse::SYMBOL, 0x8e8e93),
            (trackpad::PAGE, trackpad::SYMBOL, 0x6e6e73),
        ] {
            if !self.present(i) || !self.matches(i) {
                continue;
            }
            side = side.child(
                row()
                    .id(("page", i))
                    .h(px(32.))
                    .mx(px(10.))
                    .px(px(8.))
                    .when(i == appearance::PAGE && self.query.is_empty(), |s| {
                        s.mt(px(14.))
                    })
                    .rounded(px(9.))
                    .gap(px(7.))
                    .cursor_pointer()
                    .when(i == self.page, |s| {
                        s.bg(c.selection).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(i != self.page, |s| s.hover(|e| e.bg(rgba(0x2222330d))))
                    .child(
                        row()
                            .size(px(20.))
                            .justify_center()
                            .rounded(px(6.))
                            .bg(rgb(color))
                            .child(mark(glyph, 16.)),
                    )
                    .child(Self::categories()[i])
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.searching = false;
                        s.select(i, cx)
                    })),
            );
        }
        let found = self.matches(self.page);
        let title = if found {
            Self::categories()[self.page]
        } else {
            &ui().no_results
        };
        let arrow = |forward: bool, enabled: bool| {
            row()
                .w(px(36.))
                .h_full()
                .justify_center()
                .id(if forward { "forward" } else { "back" })
                .text_color(rgb(if enabled { INK } else { 0xbababa }))
                .child(chrome::arrow(forward, enabled))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .on_click(cx.listener(move |s, _, _, cx| s.travel(forward, cx)))
                })
        };
        let header = row()
            .h(px(52.))
            .flex_none()
            .pl(px(8.))
            .gap(px(12.))
            .border_b_1()
            .border_color(c.line)
            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
            .child(
                chrome::capsule()
                    .child(arrow(false, self.position > 0))
                    .child(div().w(px(1.)).h(px(20.)).bg(rgb(0xc8c8ca)))
                    .child(arrow(true, self.position + 1 < self.history.len())),
            )
            .child(strong().text_size(px(15.)).child(title));
        let mut content = div().px(px(20.)).pt(px(12.)).pb(px(18.));
        if found {
            match self.page {
                0 => {
                    let mut positions = row().p(px(3.)).bg(c.selection).rounded(px(9.));
                    for (i, (edge, label)) in [
                        (Edge::Left, &ui().left_edge),
                        (Edge::Bottom, &ui().bottom_edge),
                        (Edge::Right, &ui().right_edge),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        positions = positions.child(
                            div()
                                .id(("position", i))
                                .px(px(11.))
                                .py(px(3.))
                                .rounded(px(7.))
                                .cursor_pointer()
                                .when(self.prefs.edge == edge, |s| s.bg(c.paper).shadow_sm())
                                .child(label.as_str())
                                .on_click(
                                    cx.listener(move |s, _, _, cx| s.save(|p| p.edge = edge, cx)),
                                ),
                        );
                    }
                    let preview = dock::preview(self.prefs.pixels().min(61.) as i32);
                    content = content.child(
                        div()
                            .id("dock-options")
                            .child(strong().mb(px(10.)).child("Dock"))
                            .child(
                                self.group()
                                    .child(
                                        row()
                                            .mt(px(15.))
                                            .justify_center()
                                            .w_full()
                                            .h(px(105.))
                                            .rounded(px(10.))
                                            .bg(linear_gradient(
                                                128.,
                                                linear_color_stop(rgb(0x39367e), 0.),
                                                linear_color_stop(rgb(0xd77abb), 1.),
                                            ))
                                            .child(preview),
                                    )
                                    .child(self.size_row(false, cx))
                                    .child(self.toggle(&ui().magnify, |p| &mut p.magnify, cx))
                                    .when(self.prefs.magnify, |d| d.child(self.size_row(true, cx)))
                                    .child(line(&ui().placement).child(positions))
                                    .child(self.toggle(&ui().autohide, |p| &mut p.autohide, cx))
                                    .child(self.toggle(&ui().bounce, |p| &mut p.bounce, cx))
                                    .child(self.toggle(&ui().indicators, |p| &mut p.indicators, cx))
                                    .child(self.toggle(
                                        &ui().reduce_motion,
                                        |p| &mut p.reduce_motion,
                                        cx,
                                    )),
                            )
                            .child(strong().mt(px(26.)).mb(px(10.)).child(ui().keys.as_str()))
                            .child(
                                self.group()
                                    .child(line(&ui().switch_desktops).child("⌃ ←   ⌃ →"))
                                    .child(div().h(px(1.)).bg(c.line))
                                    .child(line(&ui().switch_apps).child("⌘ Tab")),
                            ),
                    );
                }
                1 => {
                    content = content
                        .child(strong().mb(px(10.)).child(ui().clock.as_str()))
                        .child(
                            self.group()
                                .child(self.toggle(&ui().date, |p| &mut p.date, cx))
                                .child(div().h(px(1.)).bg(c.line))
                                .child(self.toggle(&ui().day, |p| &mut p.day, cx)),
                        )
                }
                appearance::PAGE => content = content.child(self.appearance(cx)),
                wallpaper::PAGE => content = content.child(self.gallery_view(cx)),
                displays::PAGE => content = content.child(self.displays_view(cx)),
                trackpad::PAGE => content = content.child(self.trackpad_view(cx)),
                mouse::PAGE => content = content.child(self.mouse_view(cx)),
                screensaver::PAGE => content = content.child(self.saver_view(cx)),
                lockscreen::PAGE => content = content.child(self.lock_view(cx)),
                users::PAGE => content = content.child(self.users_view(cx)),
                page if page == Self::update_page() => {
                    content = content.child(self.update_view(cx))
                }
                _ => content = content.child(self.network_view(cx)),
            }
        }
        if self.failed {
            content = content.child(div().text_color(rgb(0xac2222)).child(ui().failed.as_str()));
        }
        let sheet = (found && self.page == displays::PAGE)
            .then(|| self.display_sheet(cx))
            .flatten();
        base()
            .relative()
            .track_focus(&self.focus)
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if let Some(tint) = s.tint_drag.take() {
                        s.save(|p| p.tint = tint, cx);
                    }
                    if let Some((peak, value)) = s.adjusting.take() {
                        s.save(
                            |p| {
                                if peak {
                                    p.peak = value
                                } else {
                                    p.custom_size = Some(value)
                                }
                            },
                            cx,
                        )
                    }
                }),
            )
            .on_key_down(cx.listener(Self::key))
            .text_size(px(13.))
            .text_color(c.ink)
            .flex()
            .rounded(px(17.))
            .overflow_hidden()
            .child(side)
            .child(
                div()
                    .flex_1()
                    // Wrap long text instead of growing past the window.
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(c.paper)
                    .rounded_r(px(17.))
                    .child(header)
                    .child(
                        div()
                            .id(("settings-content", self.page))
                            .flex_1()
                            .overflow_y_scroll()
                            .child(content),
                    ),
            )
            .children(sheet)
            .children(self.users_overlay(cx))
    }
}
#[::core::prelude::v1::test]
fn preference_roundtrip() {
    let p = Preferences {
        dock: DockSize::Small,
        day: false,
        ..Default::default()
    };
    assert_eq!(
        toml::from_str::<Preferences>(&toml::to_string(&p).unwrap()).unwrap(),
        p
    );
    assert!(toml::from_str::<Preferences>("dock='Invalid'").is_err());
}
