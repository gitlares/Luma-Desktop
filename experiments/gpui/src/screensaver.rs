//! The preview uses the compositor and the same wallpaper as the desktop.
use super::*;
use displays::Menu;
use saver_rules::{LEVELS, MINUTES, SaverRules};

pub(super) const PAGE: usize = 10;
pub(super) const SYMBOL:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="black" stroke-width="2" fill="none" stroke-linecap="round"><rect x="2" y="4" width="20" height="15" rx="3"/><path d="M3 14C10 4 13 21 21 10M8 22h8"/></svg>"#;

#[derive(Deserialize, Debug)]
pub struct Text {
    pub title: String,
    pub speed: String,
    pub intensity: String,
    enable: String,
    preview: String,
    delay: String,
    motion: String,
    gentle: String,
    abstract_flow: String,
    battery: String,
    description: String,
    sleep: String,
    reduced: String,
    shared: String,
}
impl Settings {
    fn change_saver(&mut self, change: impl FnOnce(&mut SaverRules), cx: &mut Context<Self>) {
        let mut next = self.saver;
        change(&mut next);
        self.failed = next.save().is_err();
        if !self.failed {
            self.saver = next;
            window_command("saver-rules", "");
        }
        cx.notify()
    }
    pub(super) fn preview_saver(&mut self, cx: &mut Context<Self>) {
        if self.prefs.reduce_motion
            || self.picker.selected().is_none()
            || self.picker.status().is_some()
        {
            return;
        }
        self.failed = std::env::var_os("LUMA_CONTROL").is_none_or(|path| {
            std::os::unix::net::UnixDatagram::unbound()
                .and_then(|sock| {
                    sock.set_nonblocking(true)?;
                    sock.send_to(b"saver-preview", path)
                })
                .is_err()
        });
        cx.notify()
    }
    pub(super) fn saver_view(&self, cx: &Context<Self>) -> Div {
        let t = &ui().saver;
        let c = self.colors;
        let r = self.saver;
        let rule = || div().h(px(1.)).bg(c.line);
        let hint = |text: &'static str| div().text_size(px(12.)).text_color(c.muted).child(text);
        let entry = |text: &'static str| line(text).h(px(41.));
        let selected = self.picker.selected();
        let available =
            selected.is_some() && self.picker.status().is_none() && !self.prefs.reduce_motion;
        let mut cover = div()
            .w(px(185.))
            .h(px(113.))
            .flex_none()
            .rounded(px(10.))
            .bg(c.selection)
            .overflow_hidden();
        if let Some((_, path)) = &selected {
            cover = cover.child(
                img(path.clone())
                    .rounded(px(10.))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
        }
        let hero = row().gap(px(18.)).child(cover).child(
            div()
                .flex_1()
                .min_w_0()
                .child(strong().text_size(px(17.)).child("Fluir"))
                .child(hint(&t.description).mt(px(4.)))
                .child(
                    row().mt(px(10.)).child(
                        row()
                            .id("saver-preview")
                            .rounded(px(8.))
                            .px(px(14.))
                            .h(px(28.))
                            .bg(c.accent)
                            .text_color(white())
                            .child(t.preview.as_str())
                            .when(!available, |d| d.opacity(0.45))
                            .when(available, |d| {
                                d.cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| s.preview_saver(cx)))
                            }),
                    ),
                ),
        );
        let mut view = div().child(hero);
        if let Some(text) = self.picker.status() {
            view = view.child(hint(text).mt(px(6.)))
        } else if selected.is_none() {
            view = view.child(hint(&ui().wall_unavailable).mt(px(6.)))
        }
        let mut card = self
            .group()
            .mt(px(16.))
            .child(entry(&t.enable).child(self.switch_control(
                &t.enable,
                r.enabled,
                |s, cx| s.change_saver(|p| p.enabled = !p.enabled, cx),
                cx,
            )))
            .child(rule())
            .child(
                entry(&t.delay).child(
                    self.popup(
                        Menu::SaverDelay,
                        lockscreen::span(r.minutes * 60),
                        MINUTES
                            .iter()
                            .map(|&m| (lockscreen::span(m * 60), r.minutes == m))
                            .collect(),
                        |s, i, cx| s.change_saver(|p| p.minutes = MINUTES[i], cx),
                        cx,
                    ),
                ),
            );
        if self.lock.battery {
            card = card
                .child(rule())
                .child(entry(&t.battery).child(self.switch_control(
                    &t.battery,
                    r.battery,
                    |s, cx| s.change_saver(|p| p.battery = !p.battery, cx),
                    cx,
                )));
        }
        view = view.child(card);
        let before = |limit| limit != 0 && limit <= r.minutes;
        if self.prefs.reduce_motion {
            view = view.child(hint(&t.reduced).mt(px(6.)));
        } else if r.enabled
            && (before(self.lock.rules.adapter)
                || (r.battery && self.lock.battery && before(self.lock.rules.battery)))
        {
            view = view.child(hint(&t.sleep).mt(px(6.)));
        }
        let mut controls = self.group().mt(px(14.));
        if let Some((name, _)) = selected {
            controls = controls
                .child(entry(&ui().wallpaper).child(self.popup(
                    Menu::SaverPaper,
                    wallpaper::label(name).into(),
                    self.picker.choices(),
                    |s, i, cx| s.choose(i, cx),
                    cx,
                )))
                .child(rule());
        }
        let levels = |menu, value, pick| {
            self.popup(
                menu,
                format!("{value}%"),
                LEVELS
                    .iter()
                    .map(|&n| (format!("{n}%"), n == value))
                    .collect(),
                pick,
                cx,
            )
        };
        view.child(
            controls
                .child(entry(&t.motion).child(self.segments(
                    "flow-mode",
                    &[&t.gentle, &t.abstract_flow],
                    usize::from(r.abstract_flow),
                    |s, i, cx| s.change_saver(|p| p.abstract_flow = i == 1, cx),
                    cx,
                )))
                .child(rule())
                .child(entry(&t.speed).child(levels(
                    Menu::SaverSpeed,
                    r.speed,
                    |s: &mut Self, i, cx| s.change_saver(|p| p.speed = LEVELS[i], cx),
                )))
                .child(rule())
                .child(entry(&t.intensity).child(levels(
                    Menu::SaverIntensity,
                    r.intensity,
                    |s, i, cx| s.change_saver(|p| p.intensity = LEVELS[i], cx),
                ))),
        )
        .child(hint(&t.shared).mt(px(7.)))
    }
}
