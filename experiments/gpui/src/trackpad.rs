//! Trackpad, laid out like the macOS page. The compositor knows which devices there are and
//! applies each choice at once. This file also holds what the Mouse page shares with it.
use super::*;

pub(super) const PAGE: usize = 6;
pub(super) const SYMBOL:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 15h18"/></svg>"#;
/// Steps of the speed controls, as the compositor understands them.
const TRACKING: (i8, i8) = (-5, 5);
const SCROLLING: (i8, i8) = (0, 6);

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Page {
    pub trackpad: bool,
    pub mouse: bool,
    tab: usize,
    trackpad_speed: i8,
    pub(super) mouse_speed: i8,
    pub(super) natural: bool,
    tap: bool,
    corner: bool,
    pub(super) left_secondary: bool,
    trackpad_scroll: i8,
    pub(super) mouse_scroll: i8,
    zoom: bool,
    rotate: bool,
    swipe: u8,
}
impl Default for Page {
    fn default() -> Self {
        Self {
            trackpad: false,
            mouse: false,
            tab: 0,
            trackpad_speed: 0,
            mouse_speed: 0,
            natural: true,
            tap: false,
            corner: false,
            left_secondary: false,
            trackpad_scroll: 3,
            mouse_scroll: 3,
            zoom: true,
            rotate: true,
            swipe: 3,
        }
    }
}
/// The list the compositor leaves for Settings.
fn parse(text: &str) -> Page {
    let mut page = Page::default();
    for line in text.lines() {
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        let flag = value == "1";
        let number = |old: i8| value.parse().unwrap_or(old);
        match key {
            "devices" => {
                let mut words = value.split(' ');
                page.trackpad = words.clone().any(|w| w == "trackpad");
                page.mouse = words.any(|w| w == "mouse");
            }
            "trackpad-speed" => page.trackpad_speed = number(page.trackpad_speed),
            "mouse-speed" => page.mouse_speed = number(page.mouse_speed),
            "natural-scroll" => page.natural = flag,
            "tap-to-click" => page.tap = flag,
            "secondary-click" => page.corner = value == "bottom-right",
            "mouse-secondary" => page.left_secondary = value == "left",
            "trackpad-scroll" => page.trackpad_scroll = number(page.trackpad_scroll),
            "mouse-scroll" => page.mouse_scroll = number(page.mouse_scroll),
            "zoom" => page.zoom = flag,
            "rotate" => page.rotate = flag,
            "swipe-desktops" => page.swipe = value.parse().unwrap_or(0),
            _ => (),
        }
    }
    page
}
fn choose(key: &str, value: impl std::fmt::Display) {
    window_command(&format!("input {key} {value}"), "");
}

impl settings::Settings {
    pub(super) fn load_input(&mut self, cx: &mut Context<Self>) {
        let file = std::env::var_os("XDG_RUNTIME_DIR")
            .map(|d| PathBuf::from(d).join("input"))
            .and_then(|p| fs::read_to_string(p).ok());
        let tab = self.pointing.tab;
        self.pointing = Page {
            tab,
            ..parse(&file.unwrap_or_default())
        };
        cx.notify();
    }
    /// One of a few options in a row, like the position of the Dock.
    pub(super) fn segments(
        &self,
        id: &'static str,
        options: &[&'static str],
        on: usize,
        pick: impl Fn(&mut Self, usize, &mut Context<Self>) + Clone + 'static,
        cx: &Context<Self>,
    ) -> Div {
        let c = self.colors;
        let mut view = row().p(px(3.)).bg(c.selection).rounded(px(9.));
        for (i, label) in options.iter().enumerate() {
            let pick = pick.clone();
            view = view.child(
                div()
                    .id((id, i))
                    .px(px(11.))
                    .py(px(3.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(i == on, |s| s.bg(c.paper).shadow_sm())
                    .child(*label)
                    .on_click(cx.listener(move |s, _, _, cx| pick(s, i, cx))),
            );
        }
        view
    }
    pub(super) fn input_switch(
        &self,
        label: &'static str,
        hint: &'static str,
        on: bool,
        key: &'static str,
    ) -> Div {
        row()
            .py(px(9.))
            .w_full()
            .justify_between()
            .child(
                div().child(label).child(
                    div()
                        .text_size(px(11.))
                        .text_color(self.colors.muted)
                        .child(hint),
                ),
            )
            .child(
                row()
                    .id(key)
                    .flex_none()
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
                    .on_click(move |_, _, _| choose(key, u8::from(!on))),
            )
    }
    /// A slider with a stop for each step. Press or drag to choose one.
    pub(super) fn speed(&self, label: &'static str, key: &'static str, value: i8) -> Div {
        let (min, max) = if key.ends_with("speed") {
            TRACKING
        } else {
            SCROLLING
        };
        let width = 198. / f32::from(max - min + 1);
        let mut slider = row().gap(px(0.));
        for step in min..=max {
            slider = slider.child(
                div()
                    .id((key, (step - min) as usize))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(width))
                    .h(px(22.))
                    .cursor_pointer()
                    .child(div().h(px(4.)).w_full().bg(rgb(if step <= value {
                        BLUE
                    } else {
                        0xdcdce5
                    })))
                    .when(step == value, |d| {
                        d.child(
                            div()
                                .absolute()
                                .size(px(16.))
                                .rounded_full()
                                .bg(white())
                                .shadow_md()
                                .border_1()
                                .border_color(rgb(0xd9d9df)),
                        )
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, _| choose(key, step))
                    .on_mouse_move(move |e, _, _| {
                        if e.pressed_button == Some(MouseButton::Left) && step != value {
                            choose(key, step)
                        }
                    }),
            );
        }
        let ends = row()
            .w_full()
            .justify_between()
            .text_size(px(11.))
            .text_color(self.colors.muted)
            .child(ui().slow.as_str())
            .child(ui().fast.as_str());
        row()
            .py(px(9.))
            .w_full()
            .justify_between()
            .child(label)
            .child(div().child(slider).child(ends))
    }
    pub(super) fn divider(&self) -> Div {
        div().h(px(1.)).w_full().bg(self.colors.line)
    }
    pub(super) fn trackpad_view(&self, cx: &Context<Self>) -> Div {
        let p = &self.pointing;
        if !p.trackpad {
            return div().child(
                div()
                    .text_color(self.colors.muted)
                    .child(ui().no_trackpad.as_str()),
            );
        }
        let tabs = [
            ui().point_click.as_str(),
            ui().scroll_zoom.as_str(),
            ui().more_gestures.as_str(),
        ];
        let tabs = self.segments(
            "trackpad-tab",
            &tabs,
            p.tab,
            |s, i, cx| {
                s.pointing.tab = i;
                cx.notify()
            },
            cx,
        );
        let group = self.group().py(px(3.));
        let group = match p.tab {
            0 => {
                let clicks = [ui().two_fingers.as_str(), ui().bottom_right.as_str()];
                group
                    .child(self.speed(&ui().tracking_speed, "trackpad-speed", p.trackpad_speed))
                    .child(self.divider())
                    .child(
                        row()
                            .py(px(9.))
                            .w_full()
                            .justify_between()
                            .child(ui().secondary_click.as_str())
                            .child(self.segments(
                                "secondary",
                                &clicks,
                                usize::from(p.corner),
                                |_, i, _| {
                                    choose("secondary-click", ["two-fingers", "bottom-right"][i])
                                },
                                cx,
                            )),
                    )
                    .child(self.divider())
                    .child(self.input_switch(&ui().tap_to_click, &ui().tap_hint, p.tap, "tap-to-click"))
            }
            1 => group
                .child(self.input_switch(
                    &ui().natural_scrolling,
                    &ui().natural_hint,
                    p.natural,
                    "natural-scroll",
                ))
                .child(self.divider())
                .child(self.speed(&ui().scrolling_speed, "trackpad-scroll", p.trackpad_scroll))
                .child(self.divider())
                .child(self.input_switch(&ui().zoom_in_out, &ui().zoom_hint, p.zoom, "zoom"))
                .child(self.divider())
                .child(self.input_switch(&ui().rotate_gesture, &ui().rotate_hint, p.rotate, "rotate")),
            _ => {
                let fingers = [
                    ui().swipe_off.as_str(),
                    ui().three_fingers.as_str(),
                    ui().four_fingers.as_str(),
                ];
                let on = match p.swipe {
                    3 => 1,
                    4 => 2,
                    _ => 0,
                };
                group.child(
                    div()
                        .py(px(9.))
                        .child(ui().swipe_desktops.as_str())
                        .child(
                            div()
                                .mb(px(8.))
                                .text_size(px(11.))
                                .text_color(self.colors.muted)
                                .child(ui().swipe_hint.as_str()),
                        )
                        .child(row().child(self.segments(
                            "swipe",
                            &fingers,
                            on,
                            |_, i, _| choose("swipe-desktops", ["off", "3", "4"][i]),
                            cx,
                        ))),
                )
            }
        };
        div()
            .child(row().justify_center().mb(px(12.)).child(tabs))
            .child(group)
    }
}

#[::core::prelude::v1::test]
fn reads_what_the_compositor_writes() {
    let page = parse(
        "devices trackpad\ntrackpad-speed -3\nnatural-scroll 0\ntap-to-click 1\n\
         secondary-click bottom-right\nswipe-desktops off\nunknown 1\nmouse-scroll x\n",
    );
    assert!(page.trackpad && !page.mouse && page.tap && page.corner && !page.natural);
    assert_eq!((page.trackpad_speed, page.swipe, page.mouse_scroll), (-3, 0, 3));
    assert_eq!(parse(""), Page { ..Default::default() });
    assert!(parse("devices trackpad mouse").mouse);
}
