//! Displays, laid out like the macOS page: pictures of each display, how it is used, its
//! resolution and refresh rate, and a sheet to arrange them. The compositor decides what is
//! possible and undoes a mode that nobody confirms.
use super::*;

pub(super) const PAGE: usize = 5;
pub(super) const SYMBOL:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="4.2"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.5 1.5M16.9 16.9l1.5 1.5M18.4 5.6l-1.5 1.5M7.1 16.9l-1.5 1.5"/></svg>"#;
const CHECK:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m4 10 4 4 8-9"/></svg>"#;
const CHEVRONS:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 7.5 4-4 4 4M6 12.5l4 4 4-4"/></svg>"#;
/// From larger text to more space.
const SCALES: [f64; 5] = [2., 1.75, 1.5, 1.25, 1.];
const SHEET: (f32, f32) = (452., 250.);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Main,
    Extended,
    Mirror,
    Off,
}
impl Role {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Main, "main"),
        (Self::Extended, "extended"),
        (Self::Mirror, "mirror"),
        (Self::Off, "off"),
    ];
    fn parse(text: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == text).map(|(r, _)| *r)
    }
    fn name(self) -> &'static str {
        Self::ALL.iter().find(|(r, _)| *r == self).unwrap().1
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Mode {
    size: (i32, i32),
    mhz: i32,
    native: bool,
}
impl Mode {
    fn parse(text: &str) -> Option<Self> {
        let (size, mhz) = text.split_once('@')?;
        let (w, h) = size.split_once('x')?;
        Some(Self {
            size: (w.parse().ok()?, h.parse().ok()?),
            mhz: mhz.parse().ok()?,
            native: false,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Display {
    name: String,
    label: String,
    built_in: bool,
    role: Role,
    at: (i32, i32),
    size: (i32, i32),
    mhz: i32,
    /// None when Luma picks it.
    scale: Option<f64>,
    automatic: f64,
    modes: Vec<Mode>,
}
impl Display {
    fn title(&self) -> String {
        if self.built_in {
            ui().built_in_display.clone()
        } else if self.label.is_empty() {
            ui().external_display.clone()
        } else {
            self.label.clone()
        }
    }
    fn logical(&self, scale: f64) -> (i32, i32) {
        let side = |n: i32| (f64::from(n) / scale).round() as i32;
        (side(self.size.0), side(self.size.1))
    }
    fn area(&self) -> (i32, i32) {
        self.logical(self.scale.unwrap_or(self.automatic))
    }
    fn native(&self) -> Option<&Mode> {
        self.modes.iter().find(|m| m.native).or(self.modes.first())
    }
    /// Each size once, largest first. By default only those with the shape of the display.
    fn sizes(&self, all: bool) -> Vec<(i32, i32)> {
        let Some(native) = self.native().map(|m| m.size) else {
            return vec![];
        };
        let shape = |s: (i32, i32)| f64::from(s.0) / f64::from(s.1);
        let mut list: Vec<(i32, i32)> = vec![];
        for m in &self.modes {
            let alike = (shape(m.size) - shape(native)).abs() < 0.02;
            if !list.contains(&m.size) && (all || alike || m.size == self.size) {
                list.push(m.size);
            }
        }
        list
    }
    fn rates(&self, size: (i32, i32)) -> Vec<i32> {
        let mut list: Vec<_> = self.modes.iter().filter(|m| m.size == size).collect();
        list.sort_by_key(|m| std::cmp::Reverse(m.mhz));
        list.iter().map(|m| m.mhz).collect()
    }
    /// Keep the refresh rate when another size offers it, or else the closest one.
    fn resize(&mut self, size: (i32, i32)) {
        let near = |mhz: &i32| (mhz - self.mhz).abs();
        if let Some(mhz) = self.rates(size).into_iter().min_by_key(near) {
            (self.size, self.mhz) = (size, mhz);
        }
    }
    /// Scales that leave enough room for Luma's windows.
    fn scales(&self) -> Vec<f64> {
        let fits = |s: &f64| {
            let (w, h) = self.logical(*s);
            *s == self.automatic || (w >= 1024 && h >= 600)
        };
        SCALES.into_iter().filter(fits).collect()
    }
    fn part(&self) -> String {
        let scale = self.scale.map_or("auto".into(), |s| s.to_string());
        let ((w, h), (x, y)) = (self.size, self.at);
        let role = self.role.name();
        format!("{} {role} {x},{y} {w}x{h}@{} {scale}", self.name, self.mhz)
    }
}
/// The list the compositor leaves for Settings, and the seconds left to confirm a change.
fn parse(text: &str) -> (Vec<Display>, Option<u64>) {
    let (mut list, mut trial): (Vec<Display>, _) = (vec![], None);
    for line in text.lines() {
        let Some((kind, rest)) = line.split_once(' ') else {
            continue;
        };
        let words: Vec<_> = rest.split(' ').collect();
        match (kind, &words[..], list.last_mut()) {
            ("display", [name, place, role, at, label @ ..], _) => {
                let at = at.split_once(',');
                let at = at.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
                let (Some(role), Some(at)) = (Role::parse(role), at) else {
                    continue;
                };
                list.push(Display {
                    name: (*name).into(),
                    label: label.join(" ").trim().into(),
                    built_in: *place == "built-in",
                    role,
                    at,
                    size: (0, 0),
                    mhz: 0,
                    scale: None,
                    automatic: 1.,
                    modes: vec![],
                });
            }
            ("now", [mode, scale, automatic], Some(d)) => {
                if let Some(m) = Mode::parse(mode) {
                    (d.size, d.mhz) = (m.size, m.mhz);
                }
                d.scale = scale.parse().ok();
                d.automatic = automatic.parse().unwrap_or(1.);
            }
            ("mode", [mode, native @ ..], Some(d)) => d.modes.extend(Mode::parse(mode).map(|m| {
                Mode {
                    native: *native == ["native"],
                    ..m
                }
            })),
            ("trial", [seconds], _) => trial = seconds.parse().ok(),
            _ => (),
        }
    }
    list.retain(|d| d.size.0 > 0 && d.size.1 > 0);
    (list, trial)
}
/// Give one display another use and keep exactly one main display.
fn assign(list: &mut [Display], index: usize, role: Role) {
    let was_main = list[index].role == Role::Main;
    match role {
        Role::Main => {
            for d in list.iter_mut().filter(|d| d.role == Role::Main) {
                d.role = Role::Extended;
            }
            if matches!(list[index].role, Role::Mirror | Role::Off) {
                list[index].at = (0, 0);
            }
            list[index].role = Role::Main;
        }
        _ => {
            if was_main {
                let Some(other) = (0..list.len()).find(|&i| i != index) else {
                    return;
                };
                assign(list, other, Role::Main);
            }
            // A display that starts to extend goes to the right of the others.
            if role == Role::Extended && matches!(list[index].role, Role::Mirror | Role::Off) {
                let used = list.iter().filter(|d| matches!(d.role, Role::Main | Role::Extended));
                let right = used.map(|d| d.at.0 + d.area().0).max().unwrap_or(0);
                list[index].at = (right, 0);
            }
            list[index].role = role;
        }
    }
}
fn hertz(mhz: i32) -> String {
    let text = if (mhz % 1000).min(1000 - mhz % 1000) <= 5 {
        ((mhz + 500) / 1000).to_string()
    } else {
        let text = format!("{:.2}", f64::from(mhz) / 1000.);
        text.replace('.', &ui().decimal_mark)
    };
    format!("{text} {}", ui().hertz)
}
fn size_text((w, h): (i32, i32)) -> String {
    format!("{w} × {h}")
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Menu {
    Use,
    Rate,
    // On Lock Screen.
    Battery,
    Adapter,
    Password,
    SaverDelay,
    SaverSpeed,
    SaverIntensity,
    SaverPaper,
}
#[derive(Clone)]
enum Drag {
    Display {
        index: usize,
        from: Point<Pixels>,
        by: (i32, i32),
        zoom: f32,
        origin: (f32, f32),
    },
    /// The menu bar, which makes the display it is dropped on the main one.
    Bar(Point<Pixels>),
}
#[derive(Default)]
pub(super) struct Page {
    list: Vec<Display>,
    selected: String,
    menu: Option<Menu>,
    arranging: bool,
    drag: Option<Drag>,
    all: bool,
    trial: Option<u64>,
    /// Ignores the countdown of an earlier trial.
    round: usize,
    failed: bool,
}
impl Page {
    fn index(&self) -> usize {
        let found = self.list.iter().position(|d| d.name == self.selected);
        let main = || self.list.iter().position(|d| d.role == Role::Main);
        found.or_else(main).unwrap_or(0)
    }
}
fn send(list: &[Display]) {
    let parts: Vec<_> = list
        .iter()
        .filter(|d| d.role != Role::Off)
        .map(Display::part)
        .collect();
    window_command(&format!("display set {}", parts.join(";")), "");
}

/// Bounds of the arranged displays, in points of the desktop.
fn extent(list: &[Display]) -> (i32, i32, i32, i32) {
    let used = || list.iter().filter(|d| matches!(d.role, Role::Main | Role::Extended));
    let left = used().map(|d| d.at.0).min().unwrap_or(0);
    let top = used().map(|d| d.at.1).min().unwrap_or(0);
    let right = used().map(|d| d.at.0 + d.area().0).max().unwrap_or(1);
    let bottom = used().map(|d| d.at.1 + d.area().1).max().unwrap_or(1);
    (left, top, right - left, bottom - top)
}
fn sky() -> Background {
    linear_gradient(
        135.,
        linear_color_stop(rgb(0x78b6ee), 0.),
        linear_color_stop(rgb(0x452673), 1.),
    )
}

impl settings::Settings {
    pub(super) fn load_displays(&mut self, cx: &mut Context<Self>) {
        let file = std::env::var_os("XDG_RUNTIME_DIR")
            .map(|d| PathBuf::from(d).join("displays"))
            .and_then(|p| fs::read_to_string(p).ok());
        let (list, trial) = parse(&file.unwrap_or_default());
        let page = &mut self.displays;
        // Positions are only known to the compositor after a drop.
        if !matches!(page.drag, Some(Drag::Display { .. })) || page.list.len() != list.len() {
            page.drag = None;
            page.list = list;
        }
        page.arranging &= page.list.len() > 1;
        page.trial = trial;
        page.round += 1;
        if trial.is_some() {
            page.failed = false;
            page.menu = None;
            self.count_down(cx);
        }
        cx.notify();
    }
    pub(super) fn display_failed(&mut self, cx: &mut Context<Self>) {
        self.displays.failed = true;
        cx.notify();
    }
    fn count_down(&self, cx: &mut Context<Self>) {
        let round = self.displays.round;
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let more = view.update(cx, |s, cx| {
                    let page = &mut s.displays;
                    if page.round != round {
                        return false;
                    }
                    page.trial = page.trial.and_then(|n| n.checked_sub(1)).filter(|n| *n > 0);
                    cx.notify();
                    page.trial.is_some()
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }
    fn change(&mut self, edit: impl FnOnce(&mut Vec<Display>, usize), cx: &mut Context<Self>) {
        let index = self.displays.index();
        if self.displays.list.is_empty() {
            return;
        }
        self.displays.menu = None;
        self.displays.failed = false;
        self.displays.selected = self.displays.list[index].name.clone();
        let mut list = self.displays.list.clone();
        edit(&mut list, index);
        send(&list);
        cx.notify();
    }
    fn answer(&mut self, keep: bool, cx: &mut Context<Self>) {
        self.displays.trial = None;
        self.displays.round += 1;
        window_command(if keep { "display keep" } else { "display revert" }, "");
        cx.notify();
    }
    /// Returns whether the page used the key.
    pub(super) fn display_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let page = &mut self.displays;
        let trial = page.trial.is_some();
        match key {
            "enter" if trial => self.answer(true, cx),
            "escape" if trial => self.answer(false, cx),
            "escape" if page.drag.is_some() => page.drag = None,
            "escape" if page.menu.is_some() => page.menu = None,
            "enter" | "escape" if page.arranging => page.arranging = false,
            _ => return false,
        }
        cx.notify();
        true
    }
    fn button(&self, id: &'static str, text: &str, primary: bool) -> Stateful<Div> {
        let c = self.colors;
        row()
            .id(id)
            .justify_center()
            .h(px(24.))
            .px(px(12.))
            .rounded(px(7.))
            .cursor_pointer()
            .bg(if primary { c.accent } else { c.selection })
            .when(primary, |d| d.text_color(white()))
            .hover(|d| d.opacity(0.85))
            .child(text.to_owned())
    }
    /// A pop-up button and, while open, its list.
    pub(super) fn popup(
        &self,
        menu: Menu,
        value: String,
        items: Vec<(String, bool)>,
        pick: fn(&mut Self, usize, &mut Context<Self>),
        cx: &Context<Self>,
    ) -> Div {
        let c = self.colors;
        let open = self.displays.menu == Some(menu);
        let many = items.len() > 1;
        let id = menu as usize;
        let mut view = div().relative().child(
            row()
                .id(("popup", id))
                .h(px(24.))
                .pl(px(9.))
                .pr(px(5.))
                .gap(px(6.))
                .rounded(px(7.))
                .when(many, |d| {
                    d.cursor_pointer().bg(c.selection).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.displays.menu = (!open).then_some(menu);
                            cx.notify()
                        },
                    ))
                })
                .child(value)
                .when(many, |d| {
                    d.child(svg().data(CHEVRONS).size(px(13.)).text_color(c.ink))
                }),
        );
        if open && many {
            let mut list = div()
                .id(("popup-list", id))
                .occlude()
                .min_w(px(150.))
                .max_h(px(260.))
                .overflow_y_scroll()
                .p(px(5.))
                .rounded(px(10.))
                .bg(c.paper)
                .border_1()
                .border_color(c.line)
                .shadow_lg()
                .text_color(c.ink)
                .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                    s.displays.menu = None;
                    cx.notify()
                }));
            for (i, (text, on)) in items.into_iter().enumerate() {
                list = list.child(
                    row()
                        .id(("popup-item", i))
                        .h(px(24.))
                        .pl(px(6.))
                        .pr(px(14.))
                        .gap(px(6.))
                        .rounded(px(6.))
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .hover(|d| d.bg(c.accent).text_color(white()))
                        .child(div().w(px(13.)).when(on, |d| {
                            d.child(svg().data(CHECK).size(px(12.)).text_color(c.ink))
                        }))
                        .child(text)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.displays.menu = None;
                            pick(s, i, cx);
                            cx.notify()
                        })),
                );
            }
            view = view.child(
                div().absolute().right_0().top(px(27.)).child(
                    deferred(
                        anchored()
                            .anchor(gpui::Anchor::TopRight)
                            .snap_to_window_with_margin(px(8.))
                            .child(list),
                    )
                    .with_priority(1),
                ),
            );
        }
        view
    }
    fn uses(&self, index: usize) -> Vec<(Role, String, bool)> {
        let list = &self.displays.list;
        let now = list[index].role;
        let other = list
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .max_by_key(|(_, d)| d.role == Role::Main)
            .map(|(_, d)| d.title())
            .unwrap_or_default();
        vec![
            (Role::Main, ui().main_display.clone(), now == Role::Main),
            (
                Role::Extended,
                ui().extended_display.clone(),
                now == Role::Extended,
            ),
            (
                Role::Mirror,
                format!("{} {other}", ui().mirror_for),
                now == Role::Mirror,
            ),
        ]
    }
    pub(super) fn displays_view(&self, cx: &Context<Self>) -> Div {
        let c = self.colors;
        let page = &self.displays;
        if page.list.is_empty() {
            let note = ui().displays_unavailable.as_str();
            return div().text_color(c.muted).child(note);
        }
        let index = page.index();
        let d = &page.list[index];
        let several = page.list.len() > 1;

        let mut pictures = row().items_end().justify_center().gap(px(22.));
        for (i, d) in page.list.iter().enumerate() {
            let on = i == index;
            let wide = d.size.0 as f32 / d.size.1 as f32;
            let (w, h) = (74. * wide.clamp(0.6, 2.4), 74.);
            let screen = div()
                .w(px(w))
                .h(px(h))
                .rounded(px(5.))
                .border_3()
                .border_color(rgb(0x17171a))
                .bg(if d.role == Role::Off {
                    rgb(0x3b3b40).into()
                } else {
                    sky()
                })
                .when(d.role == Role::Main, |s| {
                    s.child(div().w_full().h(px(5.)).bg(rgba(0xffffffb0)))
                });
            let stand = if d.built_in {
                div()
                    .w(px(w + 18.))
                    .h(px(5.))
                    .rounded_b(px(5.))
                    .bg(rgb(0xa7a7ad))
            } else {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(div().w(px(18.)).h(px(9.)).bg(rgb(0x9a9aa0)))
                    .child(div().w(px(40.)).h(px(3.)).rounded(px(2.)).bg(rgb(0xb5b5ba)))
            };
            let name = d.name.clone();
            pictures = pictures.child(
                div()
                    .id(("display", i))
                    .flex()
                    .flex_col()
                    .items_center()
                    .cursor_pointer()
                    .child(screen)
                    .child(stand)
                    .child(
                        div()
                            .mt(px(7.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .text_size(px(12.))
                            .max_w(px(190.))
                            .truncate()
                            .when(on && several, |s| s.bg(c.accent).text_color(white()))
                            .child(d.title()),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.displays.selected = name.clone();
                        s.displays.menu = None;
                        cx.notify()
                    })),
            );
        }
        let mut view = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(div().pt(px(10.)).pb(px(4.)).child(pictures));
        if several {
            view = view.child(row().justify_end().child(
                self.button("arrange", &ui().arrange, false).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.displays.arranging = true;
                        s.displays.menu = None;
                        cx.notify()
                    },
                )),
            ));
            let uses = self.uses(index);
            let current = uses.iter().find(|u| u.2).map(|u| u.1.clone());
            view = view.child(self.group().child(line(&ui().use_as).child(self.popup(
                Menu::Use,
                current.unwrap_or_else(|| ui().display_off.clone()),
                uses.into_iter().map(|u| (u.1, u.2)).collect(),
                |s, i, cx| {
                    let role = [Role::Main, Role::Extended, Role::Mirror][i];
                    s.change(|list, index| assign(list, index, role), cx)
                },
                cx,
            ))));
        }

        let dense = d.built_in || d.automatic > 1.;
        let listed = !dense || page.all;
        let mut card = self.group().py(px(10.));
        if dense {
            card = card.child(self.scales_view(d, cx));
        }
        if listed {
            card = card.child(self.sizes_view(d, cx));
        }
        if d.sizes(true).len() > d.sizes(false).len() || (dense && d.sizes(true).len() > 1) {
            let on = page.all;
            card = card.child(div().h(px(1.)).mt(px(8.)).bg(c.line)).child(
                row()
                    .h(px(36.))
                    .justify_between()
                    .text_color(c.muted)
                    .child(ui().show_all_resolutions.as_str())
                    .child(self.switch("all-sizes", on).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.displays.all = !on;
                            cx.notify()
                        },
                    ))),
            );
        }
        view = view.child(card);

        let rates = d.rates(d.size);
        view = view.child(self.group().child(line(&ui().refresh_rate).child(self.popup(
            Menu::Rate,
            hertz(d.mhz),
            rates.iter().map(|r| (hertz(*r), *r == d.mhz)).collect(),
            |s, i, cx| {
                s.change(
                    |list, index| {
                        let d = &mut list[index];
                        if let Some(mhz) = d.rates(d.size).get(i) {
                            d.mhz = *mhz;
                        }
                    },
                    cx,
                )
            },
            cx,
        ))));
        if page.failed {
            let note = ui().display_error.as_str();
            view = view.child(div().text_color(rgb(0xb02a25)).child(note));
        }
        view
    }
    fn switch(&self, id: &'static str, on: bool) -> Stateful<Div> {
        row()
            .id(id)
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
    }
    /// Pictures from larger text to more space, for displays with small pixels.
    fn scales_view(&self, d: &Display, cx: &Context<Self>) -> Div {
        let c = self.colors;
        let scales = d.scales();
        let now = d.scale.unwrap_or(d.automatic);
        let last = scales.len() - 1;
        let mut strip = row().justify_center().items_start().gap(px(8.));
        for (i, &scale) in scales.iter().enumerate() {
            let on = scale == now;
            let caption = if scale == d.automatic {
                ui().default_size.as_str()
            } else if i == 0 {
                &ui().larger_text
            } else if i == last {
                &ui().more_space
            } else {
                ""
            };
            let automatic = d.automatic;
            strip = strip.child(
                div()
                    .id(("scale", i))
                    .w(px(84.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .cursor_pointer()
                    .child(
                        div()
                            .rounded(px(9.))
                            .border_2()
                            .p(px(2.))
                            .border_color(if on { c.accent } else { rgba(0) })
                            .child(
                                div()
                                    .w(px(74.))
                                    .h(px(48.))
                                    .p(px(5.))
                                    .rounded(px(6.))
                                    .overflow_hidden()
                                    .bg(rgb(0xffffff))
                                    .border_1()
                                    .border_color(c.line)
                                    .text_color(rgb(INK))
                                    .text_size(px(7. * scale as f32))
                                    .line_height(px(9. * scale as f32))
                                    .child(ui().sample_text.as_str()),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(3.))
                            .text_size(px(11.))
                            .text_color(if on { c.ink } else { c.muted })
                            .when(on, |s| s.font_weight(FontWeight::SEMIBOLD))
                            .child(caption),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.change(
                            |list, i| list[i].scale = (scale != automatic).then_some(scale),
                            cx,
                        )
                    })),
            );
        }
        let looks = format!("{} {}", ui().looks_like, size_text(d.area()));
        div().child(strip).child(
            row()
                .mt(px(8.))
                .justify_center()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(looks),
        )
    }
    fn sizes_view(&self, d: &Display, cx: &Context<Self>) -> Div {
        let c = self.colors;
        let native = d.native().map(|m| m.size);
        let mut rows = div()
            .id("sizes")
            .mt(px(6.))
            .max_h(px(190.))
            .overflow_y_scroll()
            .rounded(px(7.))
            .border_1()
            .border_color(c.line)
            .bg(c.paper);
        for (i, size) in d.sizes(self.displays.all).into_iter().enumerate() {
            let on = size == d.size;
            let mut text = size_text(size);
            if Some(size) == native {
                text = format!("{text} ({})", ui().default_size);
            }
            rows = rows.child(
                row()
                    .id(("size", i))
                    .h(px(25.))
                    .px(px(10.))
                    .cursor_pointer()
                    .when(on, |r| r.bg(c.accent).text_color(white()))
                    .when(!on, |r| r.hover(|h| h.bg(c.selection)))
                    .child(text)
                    .when(!on, |r| {
                        r.on_click(cx.listener(move |s, _, _, cx| {
                            s.change(
                                |list, i| {
                                    list[i].resize(size);
                                    list[i].scale = None;
                                },
                                cx,
                            )
                        }))
                    }),
            );
        }
        div().child(ui().resolution.as_str()).child(rows)
    }

    /// Covers the page while displays are arranged or a mode waits for confirmation.
    pub(super) fn display_sheet(&self, cx: &Context<Self>) -> Option<Div> {
        let page = &self.displays;
        let content = if let Some(left) = page.trial {
            self.confirm_view(left, cx)
        } else if page.arranging {
            self.arrange_view(cx)
        } else {
            return None;
        };
        let c = self.colors;
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(17.))
                .bg(rgba(0x00000038))
                .child(
                    div()
                        .p(px(18.))
                        .rounded(px(14.))
                        .bg(c.paper)
                        .border_1()
                        .border_color(c.line)
                        .shadow_lg()
                        .child(content),
                ),
        )
    }
    fn confirm_view(&self, left: u64, cx: &Context<Self>) -> Div {
        let note = ui().display_reverts.replace("{}", &left.to_string());
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(strong().child(ui().keep_display.as_str()))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(self.colors.muted)
                    .child(note),
            )
            .child(
                row()
                    .mt(px(4.))
                    .justify_end()
                    .gap(px(9.))
                    .child(
                        self.button("revert", &ui().revert, false)
                            .on_click(cx.listener(|s, _, _, cx| s.answer(false, cx))),
                    )
                    .child(
                        self.button("keep", &ui().keep, true)
                            .on_click(cx.listener(|s, _, _, cx| s.answer(true, cx))),
                    ),
            )
    }
    fn arrange_view(&self, cx: &Context<Self>) -> Div {
        let c = self.colors;
        let page = &self.displays;
        let (left, top, w, h) = extent(&page.list);
        // Leave room to drag a display to any side.
        let fit = (SHEET.0 / (w as f32 * 1.7)).min(SHEET.1 / (h as f32 * 1.7));
        let start = (
            (SHEET.0 - w as f32 * fit) / 2. - left as f32 * fit,
            (SHEET.1 - h as f32 * fit) / 2. - top as f32 * fit,
        );
        // The view holds still during a drag.
        let (zoom, origin) = match &page.drag {
            Some(Drag::Display { zoom, origin, .. }) => (*zoom, *origin),
            _ => (fit, start),
        };
        let mut stage = div()
            .relative()
            .w(px(SHEET.0))
            .h(px(SHEET.1))
            .rounded(px(9.))
            .overflow_hidden()
            .bg(c.card)
            .border_1()
            .border_color(c.line);
        let moving = match &page.drag {
            Some(Drag::Display { index, .. }) => Some(*index),
            _ => None,
        };
        let mut order: Vec<_> = (0..page.list.len()).collect();
        // Mirrors sit behind the main display.
        order.sort_by_key(|i| (Some(*i) == moving, page.list[*i].role != Role::Mirror));
        let main = page.list.iter().find(|d| d.role == Role::Main);
        for i in order {
            let d = &page.list[i];
            if d.role == Role::Off {
                continue;
            }
            let (mut w, mut h) = d.area();
            let mut at = d.at;
            // An edge of each mirror stays in reach, to drag it away again.
            let mut aside = 0.;
            if d.role == Role::Mirror && let Some(main) = main {
                ((w, h), at, aside) = (main.area(), main.at, 12.);
            }
            if let Some(Drag::Display { index, by, .. }) = &page.drag
                && *index == i
            {
                at = (at.0 + by.0, at.1 + by.1);
            }
            let tile = div()
                .id(("tile", i))
                .absolute()
                .left(px(origin.0 + at.0 as f32 * zoom + aside))
                .top(px(origin.1 + at.1 as f32 * zoom + aside))
                .w(px(w as f32 * zoom))
                .h(px(h as f32 * zoom))
                .rounded(px(4.))
                .border_2()
                .border_color(if i == page.index() {
                    c.accent
                } else {
                    rgb(0x2b2b30)
                })
                .bg(sky())
                .cursor_pointer()
                .flex()
                .flex_col()
                .items_center()
                .text_color(white())
                .text_size(px(11.))
                .when(d.role == Role::Main, |t| {
                    t.child(
                        div()
                            .id("menu-bar")
                            .w_full()
                            .h(px(9.))
                            .bg(rgba(0xffffffe0))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                                    s.displays.drag = Some(Drag::Bar(e.position));
                                    cx.stop_propagation();
                                    cx.notify()
                                }),
                            ),
                    )
                })
                .child(div().mt(px(6.)).px(px(4.)).max_w_full().truncate().child(d.title()))
                .when(d.role == Role::Mirror, |t| {
                    t.child(div().opacity(0.8).child(ui().mirrored.as_str()))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                        s.displays.selected = s.displays.list[i].name.clone();
                        s.displays.drag = Some(Drag::Display {
                            index: i,
                            from: e.position,
                            by: (0, 0),
                            zoom,
                            origin,
                        });
                        cx.notify()
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |s, _, _, cx| {
                        if matches!(s.displays.drag, Some(Drag::Bar(_))) {
                            s.displays.drag = None;
                            if s.displays.list[i].role != Role::Main {
                                s.change(|list, _| assign(list, i, Role::Main), cx);
                            }
                        }
                    }),
                );
            stage = stage.child(tile);
        }
        stage = stage
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                match &mut s.displays.drag {
                    Some(Drag::Display { from, by, zoom, .. }) => {
                        let moved = e.position - *from;
                        *by = (
                            (f32::from(moved.x) / *zoom) as i32,
                            (f32::from(moved.y) / *zoom) as i32,
                        );
                    }
                    Some(Drag::Bar(at)) => *at = e.position,
                    None => return,
                }
                cx.notify()
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, e: &MouseUpEvent, _, cx| s.drop_display(e.modifiers.alt, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| s.drop_display(false, cx)),
            );
        div()
            .w(px(SHEET.0))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(strong().child(ui().arrange_displays.as_str()))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(ui().arrange_help.as_str()),
            )
            .child(stage)
            .when_some(
                match page.drag {
                    Some(Drag::Bar(at)) => Some(at),
                    _ => None,
                },
                |v, at| {
                    // The menu bar follows the pointer until it is dropped on a display.
                    v.child(deferred(
                        anchored().position(at).child(
                            div()
                                .w(px(90.))
                                .h(px(9.))
                                .rounded(px(2.))
                                .bg(rgba(0xffffffe0))
                                .border_1()
                                .border_color(c.accent),
                        ),
                    ))
                },
            )
            .child(
                row().justify_end().child(
                    self.button("done", &ui().done, true)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.displays.arranging = false;
                            s.displays.drag = None;
                            cx.notify()
                        })),
                ),
            )
    }
    fn drop_display(&mut self, option: bool, cx: &mut Context<Self>) {
        let Some(drag) = self.displays.drag.take() else {
            return;
        };
        cx.notify();
        let Drag::Display { index, by, .. } = drag else {
            return;
        };
        if by.0.abs() + by.1.abs() < 8 || index >= self.displays.list.len() {
            return;
        }
        // Show it where it was dropped until the compositor answers with the final place.
        drop_on(&mut self.displays.list, index, by, option);
        send(&self.displays.list);
    }
}
/// Option on top of another display mirrors it. Anything else extends the desktop.
fn drop_on(list: &mut [Display], index: usize, by: (i32, i32), option: bool) {
    let at = (list[index].at.0 + by.0, list[index].at.1 + by.1);
    let (w, h) = list[index].area();
    let covers = |d: &Display| {
        let (dw, dh) = d.area();
        d.at.0 < at.0 + w && at.0 < d.at.0 + dw && d.at.1 < at.1 + h && at.1 < d.at.1 + dh
    };
    let above = list
        .iter()
        .enumerate()
        .any(|(i, d)| i != index && matches!(d.role, Role::Main | Role::Extended) && covers(d));
    if option && above {
        assign(list, index, Role::Mirror);
        return;
    }
    if list[index].role == Role::Mirror {
        list[index].role = Role::Extended;
    }
    list[index].at = at;
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIST: &str = "display eDP-1 built-in extended -1280,0 \n\
        now 2560x1600@60000 auto 2\nmode 2560x1600@60000 native\n\
        display HDMI-A-1 external main 0,0 LG ULTRA HD\n\
        now 1920x1080@60000 1 1\nmode 1920x1080@74973\nmode 1920x1080@60000 native\n\
        mode 1280x1024@75025\nmode 1280x720@60000\ntrial 12\n";
    #[::core::prelude::v1::test]
    fn reads_what_the_compositor_offers() {
        let (list, trial) = parse(LIST);
        assert_eq!(trial, Some(12));
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].area(), (1280, 800));
        assert_eq!((&list[1].label[..], list[1].role), ("LG ULTRA HD", Role::Main));
        assert_eq!(list[1].rates((1920, 1080)), [74973, 60000]);
        assert_eq!(list[1].sizes(false), [(1920, 1080), (1280, 720)]);
        assert_eq!(list[1].sizes(true).len(), 3);
        assert_eq!(list[0].part(), "eDP-1 extended -1280,0 2560x1600@60000 auto");
        assert_eq!(parse("display x\nnow\nmode 1\n"), (vec![], None));
    }
    #[::core::prelude::v1::test]
    fn another_size_keeps_the_closest_refresh_rate() {
        let mut d = parse(LIST).0.remove(1);
        d.resize((1280, 1024));
        assert_eq!((d.size, d.mhz), ((1280, 1024), 75025));
        d.resize((1920, 1080));
        assert_eq!(d.mhz, 74973);
        d.resize((1, 1));
        assert_eq!(d.size, (1920, 1080));
    }
    #[::core::prelude::v1::test]
    fn there_is_always_one_main_display() {
        let roles = |index, role| {
            let mut list = parse(LIST).0;
            assign(&mut list, index, role);
            [list[0].role, list[1].role]
        };
        assert_eq!(roles(0, Role::Main), [Role::Main, Role::Extended]);
        assert_eq!(roles(1, Role::Mirror), [Role::Main, Role::Mirror]);
        assert_eq!(roles(1, Role::Extended), [Role::Main, Role::Extended]);
        assert_eq!(roles(0, Role::Mirror), [Role::Mirror, Role::Main]);
    }
    #[::core::prelude::v1::test]
    fn dropping_moves_or_mirrors() {
        let mut list = parse(LIST).0;
        drop_on(&mut list, 0, (1500, 50), false);
        assert_eq!((list[0].role, list[0].at), (Role::Extended, (220, 50)));
        drop_on(&mut list, 0, (10, 0), true);
        assert_eq!(list[0].role, Role::Mirror);
        drop_on(&mut list, 0, (3000, 0), true);
        assert_eq!(list[0].role, Role::Extended);
    }
    #[::core::prelude::v1::test]
    fn refresh_rates_read_like_the_monitor_says() {
        assert!(hertz(60000).starts_with("60 "));
        assert!(hertz(60004).starts_with("60 "));
        let mark = &ui().decimal_mark;
        assert!(hertz(59940).starts_with(&format!("59{mark}94 ")));
        assert!(hertz(74973).starts_with(&format!("74{mark}97 ")));
    }
}
