//! Mouse, laid out like the macOS page. Natural scrolling is the same switch as on Trackpad.
use super::*;

pub(super) const PAGE: usize = 7;
pub(super) const SYMBOL:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v3"/></svg>"#;

impl settings::Settings {
    pub(super) fn mouse_view(&self, cx: &Context<Self>) -> Div {
        let p = &self.pointing;
        if !p.mouse {
            return div().child(
                div()
                    .text_color(self.colors.muted)
                    .child(ui().no_mouse.as_str()),
            );
        }
        let sides = [ui().right_side.as_str(), ui().left_side.as_str()];
        div().child(
            self.group()
                .py(px(3.))
                .child(self.speed(&ui().tracking_speed, "mouse-speed", p.mouse_speed))
                .child(self.divider())
                .child(self.input_switch(
                    &ui().natural_scrolling,
                    &ui().natural_hint,
                    p.natural,
                    "natural-scroll",
                ))
                .child(self.divider())
                .child(
                    row()
                        .py(px(9.))
                        .w_full()
                        .justify_between()
                        .child(ui().secondary_click.as_str())
                        .child(self.segments(
                            "mouse-secondary",
                            &sides,
                            usize::from(p.left_secondary),
                            |_, i, _| {
                                window_command(
                                    ["input mouse-secondary right", "input mouse-secondary left"]
                                        [i],
                                    "",
                                )
                            },
                            cx,
                        )),
                )
                .child(self.divider())
                .child(self.speed(&ui().scrolling_speed, "mouse-scroll", p.mouse_scroll)),
        )
    }
}
