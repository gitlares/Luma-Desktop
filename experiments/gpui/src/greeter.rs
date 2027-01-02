//! The login screen. It runs as greetd's own user, only until someone logs in. When it ends
//! with a failure, luma-greeter opens the text login.
use super::*;
use accounts::{Account, avatar};
use field::Field;
use greetd::Outcome;
use sessions::Session;
use std::{fs, path::PathBuf};

/// luma-greeter ends without a text login after this.
const LEFT: i32 = 10;
const SESSION: &str = "/usr/bin/luma-session";
/// The last person who logged in, kept in greetd's own folder.
fn memory() -> Option<PathBuf> {
    std::env::var_os("LUMA_GREETER_STATE").map(|d| PathBuf::from(d).join("last-user"))
}
struct Greeter {
    focus: FocusHandle,
    people: Vec<Account>,
    /// Sessions that are still open, locked and on their own consoles.
    inside: Vec<Session>,
    chosen: usize,
    password: Field,
    busy: bool,
    failures: u32,
    message: Option<String>,
    battery: Option<status::Battery>,
    wallpaper: Option<PathBuf>,
}

pub fn run() {
    let people = accounts::list();
    if people.is_empty() {
        eprintln!("Luma: no accounts to show");
        std::process::exit(1);
    }
    gpui_platform::application().run(move |cx: &mut App| {
        // Only a login ends this screen. Anything else counts as a failure.
        cx.on_window_closed(|_, _| std::process::exit(1)).detach();
        let bounds = cx
            .primary_display()
            .map(|d| d.bounds())
            .unwrap_or(Bounds::new(Point::default(), size(px(1280.), px(800.))));
        let opened = cx.open_window(
            WindowOptions {
                app_id: Some("org.luma.Login".into()),
                titlebar: None,
                window_bounds: Some(WindowBounds::Fullscreen(bounds)),
                ..Default::default()
            },
            move |w, cx| {
                w.on_next_frame(|_, _| {
                    // luma-greeter waits for this before it trusts the screen.
                    if let Some(path) = std::env::var_os("LUMA_GREETER_READY") {
                        let _ = fs::write(path, "");
                    }
                });
                cx.new(|cx| Greeter::new(people, w, cx))
            },
        );
        cx.spawn(async move |_| {
            if let Err(e) = opened.await {
                eprintln!("Luma: login screen: {e}");
                std::process::exit(1);
            }
        })
        .detach();
    });
}
impl Greeter {
    fn new(people: Vec<Account>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        // Someone may have opened a session while this screen was hidden.
        cx.observe_window_activation(w, |v, _, cx| {
            v.inside = sessions::running();
            cx.notify();
        })
        .detach();
        let wanted = std::env::var("LUMA_PERSON").ok().and_then(|n| n.parse::<u32>().ok());
        let last = memory().and_then(|p| fs::read_to_string(p).ok());
        let chosen = people
            .iter()
            .position(|a| Some(a.uid) == wanted)
            .or_else(|| people.iter().position(|a| last.as_deref().map(str::trim) == Some(&a.name)))
            .unwrap_or(0);
        cx.spawn(async move |view, cx| {
            loop {
                let wait = 60_000 - Local::now().timestamp_millis().rem_euclid(60_000);
                cx.background_executor()
                    .timer(Duration::from_millis(wait.max(50) as u64))
                    .await;
                let alive = view.update(cx, |v, cx| {
                    v.battery = status::Battery::read();
                    v.inside = sessions::running();
                    cx.notify()
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
        Self {
            focus,
            people,
            inside: sessions::running(),
            chosen,
            password: Field::new(true),
            busy: false,
            failures: 0,
            message: None,
            battery: status::Battery::read(),
            wallpaper: std::env::var_os("LUMA_WALLPAPER").map(PathBuf::from),
        }
    }
    fn choose(&mut self, i: usize, cx: &mut Context<Self>) {
        if !self.busy && i != self.chosen {
            self.chosen = i;
            self.password.clear();
            self.failures = 0;
            self.message = None;
            cx.notify();
        }
    }
    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let n = self.people.len();
        match e.keystroke.key.as_str() {
            "enter" if !e.is_held => self.submit(cx),
            "escape" => {
                self.password.clear();
                self.message = None;
            }
            "tab" if e.keystroke.modifiers.shift => self.choose((self.chosen + n - 1) % n, cx),
            "tab" => self.choose((self.chosen + 1) % n, cx),
            "left" if self.password.is_empty() => self.choose((self.chosen + n - 1) % n, cx),
            "right" if self.password.is_empty() => self.choose((self.chosen + 1) % n, cx),
            _ => {
                if self.password.key(&e.keystroke, cx) {
                    self.message = None;
                }
            }
        }
        cx.notify();
    }
    /// The console where this person already has a session.
    fn console(&self, i: usize) -> Option<i32> {
        let uid = self.people.get(i)?.uid;
        self.inside.iter().find(|s| s.uid == uid).map(|s| s.console)
    }
    /// Shows that session, which asks for the password itself. Only the first login screen
    /// stays for the next person.
    fn enter(&mut self, console: i32, cx: &mut Context<Self>) {
        switch::console(console);
        let first = std::env::var("XDG_VTNR").is_ok_and(|n| n.parse() == Ok(sessions::FIRST));
        if !first {
            self.busy = true;
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                std::process::exit(LEFT);
            })
            .detach();
        }
        cx.notify();
    }
    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.inside = sessions::running();
        if let Some(n) = self.console(self.chosen) {
            return self.enter(n, cx);
        }
        let (name, uid) = {
            let a = &self.people[self.chosen];
            (a.name.clone(), a.uid)
        };
        let secret = self.password.take();
        let hint = self.failures >= 2;
        self.busy = true;
        self.message = None;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let result = greetd::log_in(&name, &secret, SESSION);
                    drop(secret);
                    if matches!(result, Ok(Outcome::Ready))
                        && let Some(path) = memory()
                    {
                        let _ = fs::write(path, name);
                    }
                    #[cfg(feature = "notifications")]
                    let hint = (hint && matches!(result, Ok(Outcome::Wrong)))
                        .then(|| authority::hint(uid))
                        .flatten();
                    #[cfg(not(feature = "notifications"))]
                    let hint = (hint, uid).0.then(String::new);
                    (result, hint)
                })
                .await;
            let _ = view.update(cx, |v, cx| v.finish(result.0, result.1, cx));
        })
        .detach();
    }
    fn finish(
        &mut self,
        result: std::io::Result<Outcome>,
        hint: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        self.message = Some(match result {
            Ok(Outcome::Ready) => {
                // greetd opens the session when the whole login screen has ended.
                std::process::exit(0);
            }
            Ok(Outcome::Wrong) => {
                self.failures += 1;
                match hint {
                    Some(h) if !h.is_empty() => ui().users.login_hint.replace("{hint}", &h),
                    _ => ui().users.login_wrong.clone(),
                }
            }
            Ok(Outcome::Refused(text)) if !text.trim().is_empty() => text,
            Ok(_) => ui().users.login_text.clone(),
            Err(e) => {
                eprintln!("Luma: login service: {e}");
                ui().users.login_text.clone()
            }
        });
        cx.notify();
    }
    fn power(&mut self, power: about::Power, cx: &mut Context<Self>) {
        cx.spawn(async move |view, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move { power.run() })
                .await;
            if !ok {
                let _ = view.update(cx, |v, cx| {
                    v.message = Some(ui().power_failed.clone());
                    cx.notify();
                });
            }
        })
        .detach();
    }
    fn person(&self, i: usize, w: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let account = &self.people[i];
        let chosen = i == self.chosen;
        let mut card = div()
            .id(("person", i))
            .flex()
            .flex_col()
            .items_center()
            .w(px(if chosen { 236. } else { 112. }))
            .gap(px(9.))
            .child(
                avatar(account, if chosen { 84. } else { 60. }).shadow_lg(),
            )
            .child(
                strong()
                    .max_w_full()
                    .truncate()
                    .text_size(px(if chosen { 15. } else { 13. }))
                    .child(account.full.clone()),
            );
        if !chosen {
            return card
                .pt(px(24.))
                .opacity(0.85)
                .cursor_pointer()
                .hover(|s| s.opacity(1.))
                .on_click(cx.listener(move |v, _, _, cx| v.choose(i, cx)));
        }
        if self.console(i).is_some() {
            return card.child(
                row()
                    .id("continue")
                    .h(px(30.))
                    .px(px(18.))
                    .rounded_full()
                    .text_size(px(13.))
                    .bg(rgba(0xffffff38))
                    .border_1()
                    .border_color(rgba(0xffffff55))
                    .cursor_pointer()
                    .child(ui().users.login_open.as_str())
                    .on_click(cx.listener(|v, _, _, cx| v.submit(cx))),
            )
            .child(div().h(px(34.)));
        }
        let go = row()
            .id("log-in")
            .flex_none()
            .size(px(20.))
            .justify_center()
            .rounded_full()
            .bg(rgba(0xffffff50))
            .child(chrome_arrow())
            .cursor_pointer()
            .on_click(cx.listener(|v, _, _, cx| v.submit(cx)));
        let faint = rgba(0xffffffc8);
        card = card.child(
            row()
                .w(px(200.))
                .h(px(30.))
                .pl(px(13.))
                .pr(px(5.))
                .gap(px(6.))
                .rounded_full()
                .text_size(px(13.))
                .bg(rgba(0xffffff38))
                .border_1()
                .border_color(rgba(0xffffff55))
                .when(self.busy, |d| d.opacity(0.6))
                .child(
                    self.password
                        .view(!self.busy, &ui().users.login_password, rgb(0xffffff), faint),
                )
                .when(w.capslock().on, |d| {
                    d.child(div().text_size(px(14.)).child("⇪"))
                })
                .when(!self.password.is_empty(), |d| d.child(go)),
        );
        card.child(
            div()
                .h(px(34.))
                .text_size(px(12.))
                .line_height(px(16.))
                .text_center()
                .child(if self.busy {
                    ui().users.login_busy.clone()
                } else {
                    self.message.clone().unwrap_or_default()
                }),
        )
    }
}
fn chrome_arrow() -> impl IntoElement {
    svg()
        .data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M4 10h12m-5-5 5 5-5 5" stroke="black" fill="none" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#)
        .size(px(12.))
        .text_color(white())
}
impl Render for Greeter {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const RESTART: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 12a7 7 0 1 1-2.2-5.1M19 3v4.5h-4.5"/></svg>"#;
        const POWER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M12 3v8M7 6.5a7.5 7.5 0 1 0 10 0"/></svg>"#;
        let now = Local::now();
        let day = &ui().users.login_days[now.weekday().num_days_from_monday() as usize];
        let mut month = ui().months[now.month0() as usize].clone();
        // The calendar starts its titles with a capital in every language.
        if day.starts_with(char::is_lowercase) {
            month = month.to_lowercase();
        }
        let date = ui()
            .users
            .login_date
            .replace("{day}", day)
            .replace("{month}", &month)
            .replace("{number}", &now.day().to_string());
        let time = now.format(&ui().users.login_clock).to_string();
        let button = |id: &'static str, glyph, label: &'static str| {
            div()
                .id(id)
                .w(px(92.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(5.))
                .text_size(px(12.))
                .cursor_pointer()
                .child(
                    row()
                        .size(px(34.))
                        .justify_center()
                        .rounded_full()
                        .bg(rgba(0xffffff30))
                        .child(mark(glyph, 18.)),
                )
                .child(label.trim_end_matches('…'))
        };
        let layout = std::env::var("XKB_DEFAULT_LAYOUT").unwrap_or_default();
        let layout = layout.split(',').next().unwrap_or_default().to_uppercase();
        let status = row()
            .absolute()
            .top(px(9.))
            .right(px(18.))
            .gap(px(15.))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(layout)
            .children(self.battery.as_ref().map(|b| format!("{}%", b.level)));
        let mut people = row()
            .w_full()
            .justify_center()
            .items_start()
            .flex_wrap()
            .gap(px(20.));
        for i in 0..self.people.len() {
            people = people.child(self.person(i, w, cx));
        }
        base()
            .relative()
            .bg(rgb(0x2b2350))
            .text_color(white())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .children(self.wallpaper.clone().map(|p| {
                img(p)
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
            }))
            .child(status)
            .child(
                div()
                    .absolute()
                    .top(px(66.))
                    .w_full()
                    .text_center()
                    .child(strong().text_size(px(22.)).line_height(px(28.)).child(date))
                    .child(
                        strong()
                            .text_size(px(108.))
                            .line_height(px(118.))
                            .opacity(0.93)
                            .child(time),
                    ),
            )
            .child(div().absolute().bottom(px(112.)).w_full().child(people))
            .child(
                row()
                    .absolute()
                    .bottom(px(30.))
                    .w_full()
                    .justify_center()
                    .gap(px(14.))
                    .child(
                        button("restart", RESTART, &ui().restart_computer).on_click(cx.listener(
                            |v, _, _, cx| v.power(about::Power::Restart, cx),
                        )),
                    )
                    .child(
                        button("shut-down", POWER, &ui().shut_down).on_click(cx.listener(
                            |v, _, _, cx| v.power(about::Power::ShutDown, cx),
                        )),
                    ),
            )
    }
}
