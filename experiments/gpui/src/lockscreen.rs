//! Lock Screen, laid out like the macOS page. The compositor applies the choices.
use super::*;
use displays::Menu;
use lock_rules::Rules;

pub(super) const PAGE: usize = 9;
pub(super) const SYMBOL:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M8 11V8a4 4 0 0 1 8 0v3"/><rect x="5" y="11" width="14" height="10" rx="2.500" fill="black"/></svg>"#;
/// The choices of macOS, in minutes. Zero means never.
const LIMITS: [u32; 13] = [1, 2, 3, 5, 10, 20, 30, 60, 90, 120, 150, 180, 0];
const DELAYS: [Option<u32>; 9] = [
    Some(0),
    Some(5),
    Some(60),
    Some(300),
    Some(900),
    Some(3600),
    Some(14400),
    Some(28800),
    None,
];

#[derive(Deserialize, Debug)]
pub struct Text {
    pub title: String,
    battery: String,
    adapter: String,
    display: String,
    pub password: String,
    pub message: String,
    message_hint: String,
    never: String,
    at_once: String,
    lasting: String,
    after: String,
    second: String,
    seconds: String,
    minute: String,
    minutes: String,
    hour: String,
    hours: String,
}
fn t() -> &'static Text {
    &ui().lock
}
/// The largest unit that needs no decimals, except for hours and a half.
pub(super) fn span(seconds: u32) -> String {
    let (n, one, many) = match seconds {
        0..60 => (seconds as f32, &t().second, &t().seconds),
        60..3600 => (seconds as f32 / 60., &t().minute, &t().minutes),
        _ => (seconds as f32 / 3600., &t().hour, &t().hours),
    };
    format!("{n} {}", if n == 1. { one } else { many })
}
fn limit(minutes: u32) -> String {
    match minutes {
        0 => t().never.clone(),
        n => t().lasting.replace("{time}", &span(n * 60)),
    }
}
fn delay(seconds: Option<u32>) -> String {
    match seconds {
        None => t().never.clone(),
        Some(0) => t().at_once.clone(),
        Some(n) => t().after.replace("{time}", &span(n)),
    }
}

pub(super) struct Page {
    pub(super) rules: Rules,
    pub(super) battery: bool,
    message: field::Field,
    editing: bool,
}
impl Page {
    pub fn load() -> Self {
        let rules = Rules::load();
        Self {
            message: field::Field::with(&rules.message),
            rules,
            battery: status::Battery::read().is_some(),
            editing: false,
        }
    }
}
impl settings::Settings {
    fn change_lock(&mut self, change: impl FnOnce(&mut Rules), cx: &mut Context<Self>) {
        change(&mut self.lock.rules);
        self.failed = self.lock.rules.save().is_err();
        window_command("lock-rules", "");
        cx.notify();
    }
    /// Returns whether the message used the key.
    pub(super) fn lock_key(&mut self, k: &Keystroke, cx: &mut Context<Self>) -> bool {
        if !self.lock.editing {
            return false;
        }
        if matches!(k.key.as_str(), "enter" | "escape" | "tab") {
            self.lock.editing = false;
            cx.notify();
            return true;
        }
        let used = self.lock.message.key(k, cx);
        if used {
            let text = self.lock.message.as_str().to_owned();
            self.change_lock(|r| r.message = text, cx);
        }
        used
    }
    pub(super) fn lock_view(&self, cx: &Context<Self>) -> Div {
        let (c, page) = (self.colors, &self.lock);
        let line = || div().h(px(1.)).bg(c.line);
        let entry = |label: &'static str, control: Div| {
            row()
                .w_full()
                .min_h(px(40.))
                .py(px(8.))
                .gap(px(14.))
                .child(div().flex_1().min_w_0().child(label))
                .child(control.flex_none())
        };
        let limits = |menu, now: u32, pick| {
            let items = LIMITS.iter().map(|&n| (limit(n), n == now)).collect();
            self.popup(menu, limit(now), items, pick, cx)
        };
        let mut card = self.group();
        if page.battery {
            let pick = |s: &mut Self, i: usize, cx: &mut Context<Self>| {
                s.change_lock(|r| r.battery = LIMITS[i], cx)
            };
            card = card
                .child(entry(&t().battery, limits(Menu::Battery, page.rules.battery, pick)))
                .child(line());
        }
        let label = if page.battery { &t().adapter } else { &t().display };
        let pick = |s: &mut Self, i: usize, cx: &mut Context<Self>| {
            s.change_lock(|r| r.adapter = LIMITS[i], cx)
        };
        let now = page.rules.password;
        let delays = DELAYS.iter().map(|&n| (delay(n), n == now)).collect();
        div()
            .child(
                card.child(entry(label, limits(Menu::Adapter, page.rules.adapter, pick)))
                    .child(line())
                    .child(entry(
                        &t().password,
                        self.popup(
                            Menu::Password,
                            delay(now),
                            delays,
                            |s, i, cx| s.change_lock(|r| r.password = DELAYS[i], cx),
                            cx,
                        ),
                    )),
            )
            .child(
                self.group().mt(px(18.)).child(
                    row()
                        .id("lock-message")
                        .h(px(44.))
                        .gap(px(14.))
                        .cursor_text()
                        .child(div().flex_none().w(px(190.)).child(t().message.as_str()))
                        .child(page.message.view(
                            page.editing,
                            &t().message_hint,
                            c.ink,
                            c.muted,
                        ))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.lock.editing = true;
                            s.searching = false;
                            cx.notify();
                        })),
                ),
            )
    }
}
