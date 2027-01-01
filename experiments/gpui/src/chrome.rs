//! Shared window furniture in logical points. Keep hit targets larger than the lens.
use super::*;

pub(super) fn lights(w: &Window, desk: Option<Entity<Desk>>) -> Div {
    // Text shaping can load an entire fallback family even at zero opacity.
    // Draw these tiny marks from paths at the output scale.
    const CLOSE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="m2 2 6 6m0-6L2 8" stroke="black" stroke-width="1.5" stroke-linecap="round"/></svg>"#;
    const MINIMIZE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1 5h8" stroke="black" stroke-width="1.6" stroke-linecap="round"/></svg>"#;
    const ZOOM:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1 1h6L1 7zm8 8H3l6-6z"/></svg>"#;
    let active = w.is_window_active();
    let mut controls = row()
        .group("lights")
        .ml(px(15.))
        .h(px(52.))
        .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move());
    for (i, (top, bottom, rim, symbol, action)) in [
        (0xff594f, 0xff998f, 0xe74940, CLOSE, Action::Close),
        (0xffb024, 0xffdc58, 0xe29512, MINIMIZE, Action::Hide),
        (0x37c525, 0x9cdd78, 0x2aa52c, ZOOM, Action::Full),
    ]
    .into_iter()
    .enumerate()
    {
        let (top, bottom, rim) = if active {
            (top, bottom, rim)
        } else {
            (0xdcdde0, 0xf2f2f5, 0xbec0c5)
        };
        let owner = desk.clone();
        controls = controls.child(
            row()
                .id([
                    ui().close.as_str(),
                    ui().minimize.as_str(),
                    ui().zoom.as_str(),
                ][i])
                .size(px(23.))
                .justify_center()
                .child(
                    row()
                        .size(px(14.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(rim))
                        .justify_center()
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(rgb(top), 0.),
                            linear_color_stop(rgb(bottom), 1.),
                        ))
                        .shadow_sm()
                        .child(
                            div()
                                .size(px(10.))
                                .opacity(0.)
                                .group_hover("lights", |s| s.opacity(1.))
                                .child(svg().data(symbol).size_full().text_color(rgba(0x18181abf))),
                        ),
                )
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, w, cx| {
                    if let Some(d) = &owner {
                        d.update(cx, |d, cx| d.action(action, cx));
                    } else {
                        match i {
                            0 => w.remove_window(),
                            1 => w.minimize_window(),
                            _ => w.toggle_fullscreen(),
                        }
                    }
                }),
        );
    }
    controls
}

pub(super) fn capsule() -> Div {
    row()
        .h(px(36.))
        .rounded_full()
        .justify_center()
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgba(0xfffffffd), 0.),
            linear_color_stop(rgba(0xf6f6f8ed), 1.),
        ))
        .border_1()
        .border_color(rgba(0x22222a24))
        .shadow_sm()
        .text_color(rgb(INK))
}

pub(super) fn arrow(forward: bool, enabled: bool) -> impl IntoElement {
    const PREV:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M13 3 6 10l7 7" stroke="black" fill="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
    const NEXT:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="m7 3 7 7-7 7" stroke="black" fill="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
    svg()
        .data(if forward { NEXT } else { PREV })
        .size(px(18.))
        .text_color(rgb(if enabled { INK } else { 0xaaaaaf }))
}
