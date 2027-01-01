//! Native appearance preferences. Preview tiles use Luma's own geometry.
use super::*;

pub(super) const PAGE: usize = 4;
pub(super) const SYMBOL:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8" stroke="black" stroke-width="1.5" fill="none"/><path d="M10 5a5 5 0 0 0 0 10v3a8 8 0 0 0 0-16z"/></svg>"#;
const ACCENTS: [u32; 8] = [
    0x087afe, 0x98429c, 0xe94395, 0xe2373b, 0xf58518, 0xffc629, 0x59b743, 0x89898d,
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Default, PartialEq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
    Auto,
}
#[derive(Clone, Copy)]
pub struct Colors {
    pub ink: Rgba,
    pub paper: Rgba,
    pub card: Rgba,
    pub muted: Rgba,
    pub side: Rgba,
    pub line: Rgba,
    pub selection: Rgba,
    pub accent: Rgba,
}
impl Preferences {
    pub fn is_dark(&self, w: &Window) -> bool {
        match self.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::Auto => matches!(
                w.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        }
    }

    pub fn colors(&self, w: &Window) -> Colors {
        let dark = self.is_dark(w);
        let accent = ACCENTS.get(self.accent as usize).copied().unwrap_or(BLUE);
        let alpha = 180 + u32::from(self.tint.min(100)) * 7 / 10;
        let pair = |light, night| rgb(if dark { night } else { light });
        Colors {
            ink: pair(0x242425, 0xf5f5f7),
            paper: pair(0xffffff, 0x1e1e20),
            card: pair(0xf7f7f7, 0x303033),
            muted: pair(0x66666a, 0xc2c2c7),
            side: rgba(if dark { 0x22222600 } else { 0xf5f5f700 } | alpha),
            line: rgba(if dark { 0xffffff28 } else { 0x11112219 }),
            selection: rgba(if dark { 0xffffff27 } else { 0x1111221a }),
            accent: rgb(accent),
        }
    }
}
fn miniature(dark: bool, split: bool) -> Div {
    let window = |dark: bool| {
        div()
            .flex_1()
            .h_full()
            .bg(rgb(if dark { 0x23232a } else { 0xffffff }))
            .child(
                div()
                    .h(px(6.))
                    .bg(rgb(if dark { 0x444450 } else { 0xe1e4ea })),
            )
            .child(
                row().p(px(4.)).gap(px(3.)).children(
                    [0xff6058, 0xffbd36, 0x2dcc46]
                        .map(|c| div().size(px(6.)).rounded_full().bg(rgb(c))),
                ),
            )
    };
    div()
        .w(px(66.))
        .h(px(44.))
        .rounded(px(6.))
        .overflow_hidden()
        .shadow_sm()
        .bg(linear_gradient(
            145.,
            linear_color_stop(rgb(if dark { 0x302586 } else { 0x9cdeff }), 0.),
            linear_color_stop(rgb(0x064eb0), 1.),
        ))
        .child(
            div()
                .mt(px(8.))
                .ml(px(2.))
                .w(px(36.))
                .h(px(10.))
                .rounded(px(3.))
                .border_2()
                .border_color(rgba(0xffffff88))
                .bg(rgb(BLUE)),
        )
        .child(
            row()
                .mt(px(4.))
                .ml(px(14.))
                .h(px(22.))
                .rounded_tl(px(8.))
                .overflow_hidden()
                .child(window(dark))
                .when(split, |s| s.child(window(true))),
        )
}
impl Settings {
    pub(super) fn appearance(&self, cx: &Context<Self>) -> Div {
        let c = self.colors;
        let mut modes = row().gap(px(10.));
        for (i, (theme, label)) in [
            (Theme::Light, &ui().light),
            (Theme::Dark, &ui().dark),
            (Theme::Auto, &ui().automatic),
        ]
        .into_iter()
        .enumerate()
        {
            let on = self.prefs.theme == theme;
            modes = modes.child(
                div()
                    .id(("theme", i))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .rounded(px(10.))
                            .border_2()
                            .p(px(2.))
                            .border_color(if on { c.accent } else { rgba(0) })
                            .child(miniature(i == 1, i == 2)),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(if on { c.ink } else { c.muted })
                            .when(on, |s| s.font_weight(FontWeight::SEMIBOLD))
                            .child(label.as_str()),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.save(|p| p.theme = theme, cx))),
            );
        }
        let tint = self.tint_drag.unwrap_or(self.prefs.tint).min(100);
        let material = rgba(0xffffff00 | (62 + u32::from(tint) * 17 / 10));
        let button = |width| {
            row()
                .justify_center()
                .h(px(36.))
                .w(px(width))
                .rounded_full()
                .bg(material)
                .border_1()
                .border_color(rgba(0x25335340))
                .shadow_sm()
                .text_color(rgb(0x304665))
        };
        let preview = div()
            .w(px(268.))
            .h(px(180.))
            .rounded(px(16.))
            .overflow_hidden()
            .relative()
            .bg(linear_gradient(
                135.,
                linear_color_stop(rgb(0x78b6ee), 0.),
                linear_color_stop(rgb(0x452673), 1.),
            ))
            .child(
                div()
                    .absolute()
                    .size(px(264.))
                    .left(px(90.))
                    .top(px(49.))
                    .rounded_full()
                    .bg(linear_gradient(
                        135.,
                        linear_color_stop(rgb(0xffce9a), 0.),
                        linear_color_stop(rgb(0xe3429e), 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top(px(94.))
                    .left(px(-78.))
                    .size(px(248.))
                    .rounded_full()
                    .bg(linear_gradient(
                        165.,
                        linear_color_stop(rgb(0x76dafb), 0.),
                        linear_color_stop(rgb(0x123669), 1.),
                    )),
            )
            .child(
                row()
                    .absolute()
                    .top(px(8.))
                    .left(px(8.))
                    .gap(px(7.))
                    .child(
                        button(68.)
                            .gap(px(12.))
                            .child(chrome::arrow(false, true))
                            .child(chrome::arrow(true, true)),
                    )
                    .child(button(36.).child(icon(MONITOR, 18.)))
                    .child(
                        button(134.)
                            .gap(px(7.))
                            .child(icon(SEARCH, 16.))
                            .child(ui().search.as_str()),
                    ),
            )
            .child(
                row()
                    .absolute()
                    .bottom_0()
                    .w_full()
                    .h(px(30.))
                    .pl(px(14.))
                    .bg(c.paper)
                    .child(strong().child("Luma Desktop")),
            );
        let mut slider = row().my(px(7.)).h(px(26.));
        for i in 0..=32usize {
            let v = ((i * 100 + 16) / 32) as u8;
            slider = slider.child(
                row()
                    .id(("tint", i))
                    .w(px(6.))
                    .h_full()
                    .cursor_pointer()
                    .child(
                        div()
                            .w_full()
                            .h(px(5.))
                            .bg(if v <= tint { c.muted } else { c.line }),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, _, cx| {
                            s.tint_drag = Some(v);
                            cx.notify()
                        }),
                    )
                    .on_mouse_move(cx.listener(move |s, _, _, cx| {
                        if s.tint_drag.is_some_and(|t| t != v) {
                            s.tint_drag = Some(v);
                            cx.notify()
                        }
                    })),
            );
        }
        let thumb = div()
            .absolute()
            .left(px(1.92 * tint as f32 - 6.))
            .w(px(19.))
            .h(px(16.))
            .rounded_full()
            .bg(white())
            .shadow_md();
        let mut swatches = row().gap(px(9.));
        for (i, value) in ACCENTS.into_iter().enumerate() {
            swatches = swatches.child(
                div()
                    .id(("accent", i))
                    .rounded_full()
                    .p(px(2.))
                    .border_2()
                    .border_color(if self.prefs.accent as usize == i {
                        c.accent
                    } else {
                        rgba(0)
                    })
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(23.))
                            .rounded_full()
                            .border_1()
                            .border_color(c.line)
                            .bg(rgb(value)),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.save(|p| p.accent = i as u8, cx))),
            );
        }
        let heading =
            |title: &'static str| strong().mt(px(24.)).mb(px(9.)).ml(px(10.)).child(title);
        div()
            .child(
                self.group()
                    .child(
                        row()
                            .items_start()
                            .justify_between()
                            .py(px(10.))
                            .child(ui().appearance.as_str())
                            .child(modes),
                    )
                    .child(div().h(px(1.)).bg(c.line))
                    .child(
                        row()
                            .justify_between()
                            .items_start()
                            .pt(px(10.))
                            .child(ui().glass_label.as_str())
                            .child(
                                div().child(preview).child(
                                    row()
                                        .text_size(px(11.))
                                        .w(px(268.))
                                        .justify_between()
                                        .text_color(c.muted)
                                        .child(ui().clear_tint.as_str())
                                        .child(slider.relative().child(thumb))
                                        .child(ui().strong_tint.as_str()),
                                ),
                            ),
                    ),
            )
            .child(heading(&ui().theme))
            .child(self.group().child(line(&ui().color).child(swatches)))
            .child(heading(&ui().window_style))
            .child(self.group().child(self.toggle(
                &ui().reduce_motion,
                |p| &mut p.reduce_motion,
                cx,
            )))
    }
}
