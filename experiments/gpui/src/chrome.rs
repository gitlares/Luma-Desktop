//! Shared window furniture in logical points. Keep hit targets larger than the lens.
use super::*;

pub(super) fn lights(w: &Window, desk: Option<Entity<Desk>>) -> Div {
    use luma_ui::WindowAction;
    luma_ui::lights(
        w,
        [
            ui().close.as_str(),
            ui().minimize.as_str(),
            ui().zoom.as_str(),
        ],
        move |button, w, cx| {
            if let Some(d) = &desk {
                let action = match button {
                    WindowAction::Close => Action::Close,
                    WindowAction::Hide => Action::Hide,
                    WindowAction::Full => Action::Full,
                };
                d.update(cx, |d, cx| d.action(action, cx));
            } else {
                match button {
                    WindowAction::Close => w.remove_window(),
                    WindowAction::Hide => w.minimize_window(),
                    WindowAction::Full => w.toggle_fullscreen(),
                }
            }
        },
    )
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
