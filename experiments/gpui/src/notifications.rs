//! Notification history belongs to the panel and lives only for this session.
#[cfg(feature = "notifications")]
pub mod bus;
use super::*;
use chrono::NaiveDate;
use std::collections::VecDeque;

pub const MENU: usize = 13;
const LIMIT: usize = 24;

#[derive(Default)]
pub struct Center {
    entries: VecDeque<Notice>,
    next: u32,
    pub unread: bool,
}

struct Notice {
    id: u32,
    app: String,
    title: String,
    time: String,
    body: String,
    #[cfg(feature = "notifications")]
    origin: Option<bus::Origin>,
}
impl Notice {
    fn new(id: u32, app: String, title: String) -> Self {
        Self {
            id,
            app,
            title,
            body: String::new(),
            time: Local::now().format("%H:%M").to_string(),
            #[cfg(feature = "notifications")]
            origin: None,
        }
    }
    fn close(self, _reason: u32) {
        #[cfg(feature = "notifications")]
        if let Some(origin) = self.origin {
            origin.closed(self.id, _reason);
        }
    }
}
impl Center {
    fn allocate(&mut self) -> u32 {
        loop {
            self.next = self.next.wrapping_add(1).max(1);
            if !self.entries.iter().any(|n| n.id == self.next) {
                return self.next;
            }
        }
    }
    pub fn post(&mut self, app: &str, title: &str, open: bool) {
        let id = self.allocate();
        self.insert(Notice::new(id, app.into(), title.into()), open);
    }
    fn insert(&mut self, n: Notice, open: bool) {
        if self.entries.len() == LIMIT {
            self.entries.pop_back().unwrap().close(4);
        }
        self.entries.push_front(n);
        self.unread = !open;
    }
    fn close(&mut self, id: u32, reason: u32) {
        if let Some(index) = self.entries.iter().position(|n| n.id == id) {
            self.entries.remove(index).unwrap().close(reason);
            if self.entries.is_empty() {
                self.unread = false;
            }
        }
    }
}

fn glass() -> Div {
    div()
        .flex()
        .flex_col()
        .p(px(16.))
        .rounded(px(23.))
        .border_1()
        .border_color(rgba(0xffffffce))
        .bg(rgba(0xf8f8fff0))
        .shadow_lg()
}

fn month_grid(day: NaiveDate) -> (u32, u32) {
    let start = day.with_day(1).unwrap();
    let end = start.checked_add_months(chrono::Months::new(1)).unwrap();
    (
        start.weekday().num_days_from_monday(),
        (end - start).num_days() as u32,
    )
}

fn calendar(day: NaiveDate) -> Div {
    let (start, days) = month_grid(day);
    let mut grid = glass().gap(px(4.)).child(
        row()
            .justify_between()
            .mb(px(8.))
            .child(
                strong()
                    .text_size(px(18.))
                    .child(ui().months[day.month0() as usize].as_str()),
            )
            .child(div().text_color(rgb(MUTED)).child(day.year().to_string())),
    );
    let mut names = row()
        .justify_between()
        .text_size(px(12.))
        .text_color(rgb(MUTED));
    for name in &ui().days {
        names = names.child(row().justify_center().w(px(34.)).child(name.as_str()));
    }
    grid = grid.child(names);
    for week in 0..(start + days).div_ceil(7) {
        let mut line = row().justify_between();
        for column in 0..7 {
            let n = (week * 7 + column + 1).saturating_sub(start);
            let cell = row().w(px(34.)).justify_center().child(
                row()
                    .justify_center()
                    .size(px(27.))
                    .rounded_full()
                    .when(n == day.day(), |b| b.text_color(white()).bg(rgb(0xd33247)))
                    .when(n > 0 && n <= days, |b| b.child(n.to_string())),
            );
            line = line.child(cell);
        }
        grid = grid.child(line);
    }
    grid
}

pub fn view(desk: &Entity<Desk>, center: &Center, height: f32) -> Div {
    let mut heading = row().justify_between().child(
        strong()
            .text_size(px(18.))
            .child(ui().notifications.as_str()),
    );
    if !center.entries.is_empty() {
        let owner = desk.clone();
        heading = heading.child(
            div()
                .id("clear-all")
                .cursor_pointer()
                .rounded(px(10.))
                .px(px(7.))
                .py(px(3.))
                .text_size(px(13.))
                .text_color(rgb(0x075bcd))
                .hover(|b| b.bg(rgba(0x1255ce16)))
                .child(ui().clear_all.as_str())
                .on_click(move |_, _, cx| {
                    owner.update(cx, |d, cx| {
                        for n in d.center.entries.drain(..) {
                            n.close(2);
                        }
                        d.center.unread = false;
                        cx.notify()
                    })
                }),
        );
    }
    let mut notices = glass().gap(px(12.)).child(heading);
    if center.entries.is_empty() {
        notices = notices.child(
            row()
                .justify_center()
                .h(px(56.))
                .text_color(rgb(MUTED))
                .child(ui().no_notifications.as_str()),
        );
    }
    for notice in &center.entries {
        let owner = desk.clone();
        let id = notice.id;
        let close = row()
            .id(("remove-notice", id as usize))
            .cursor_pointer()
            .size(px(24.))
            .rounded_full()
            .justify_center()
            .bg(rgba(0x45456e14))
            .hover(|b| b.bg(rgba(0x45456e25)))
            .child("×")
            .on_click(move |_, _, cx| {
                owner.update(cx, |d, cx| {
                    d.center.close(id, 2);
                    cx.notify()
                })
            });
        notices = notices.child(
            row()
                .gap(px(10.))
                .border_t_1()
                .border_color(rgba(0x2727401a))
                .pt(px(11.))
                .child(dock::icon_for(
                    if notice.app == ui().network { 'S' } else { 'L' },
                    36.,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            row()
                                .gap(px(6.))
                                .child(strong().flex_1().truncate().child(notice.app.clone()))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(MUTED))
                                        .child(notice.time.clone()),
                                ),
                        )
                        .child(div().text_size(px(14.)).child(notice.title.clone()))
                        .when(!notice.body.is_empty(), |b| {
                            b.child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .max_h(px(90.))
                                    .overflow_hidden()
                                    .child(notice.body.clone()),
                            )
                        }),
                )
                .child(close),
        );
    }
    div()
        .occlude()
        .absolute()
        .top(px(surfaces::BAR as f32))
        .right_0()
        .w(px(380.))
        .h(px(height - surfaces::BAR as f32))
        .child(
            div()
                .id("notification-center")
                .h_full()
                .overflow_y_scroll()
                .p(px(16.))
                .child(notices)
                .child(calendar(Local::now().date_naive()).mt(px(13.))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn history_is_bounded_and_newest_first() {
        let mut center = Center::default();
        for i in 1..=30 {
            center.post("App", &i.to_string(), false)
        }
        assert_eq!(center.entries.len(), LIMIT);
        assert_eq!(center.entries[0].title, "30");
        assert!(center.unread);
        center.close(30, 2);
        assert_eq!(center.entries[0].title, "29");
        center.post("App", "Open", true);
        assert!(!center.unread);
    }
    #[::core::prelude::v1::test]
    fn calendar_uses_monday_and_includes_leap_day() {
        assert_eq!(
            month_grid(NaiveDate::from_ymd_opt(2024, 2, 9).unwrap()),
            (3, 29)
        );
        assert_eq!(
            month_grid(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()),
            (4, 31)
        );
    }
}
