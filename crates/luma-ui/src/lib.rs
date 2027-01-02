//! Shared native controls. The application owns the window lifecycle.
pub mod name_field;
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub enum WindowAction {
    Close,
    Hide,
    Full,
}

pub fn row() -> Div {
    div().flex().flex_row().items_center()
}

pub fn lights(
    w: &Window,
    labels: [&'static str; 3],
    handle: impl Fn(WindowAction, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    // Text shaping can load an entire fallback family even at zero opacity.
    // Draw these tiny marks from paths at the output scale.
    const CLOSE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="m2 2 6 6m0-6L2 8" stroke="black" stroke-width="1.5" stroke-linecap="round"/></svg>"#;
    const MINIMIZE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1 5h8" stroke="black" stroke-width="1.6" stroke-linecap="round"/></svg>"#;
    const ZOOM:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1 1h6L1 7zm8 8H3l6-6z"/></svg>"#;
    let active = w.is_window_active();
    // Limit hover to the controls. The rest of the title bar is a drag target.
    // A Wayland leave can arrive without a final motion. GPUI's on_hover
    // observes both events, while group_hover alone only tracks movement.
    let over_window = w.is_window_hovered();
    let mut controls = row()
        .group("lights")
        .h(px(23.))
        .id("window-lights")
        .on_hover(|_, window, _| window.refresh());
    for (i, (top, bottom, rim, symbol, action)) in [
        (0xff594f, 0xff998f, 0xe74940, CLOSE, WindowAction::Close),
        (0xffb024, 0xffdc58, 0xe29512, MINIMIZE, WindowAction::Hide),
        (0x37c525, 0x9cdd78, 0x2aa52c, ZOOM, WindowAction::Full),
    ]
    .into_iter()
    .enumerate()
    {
        let (top, bottom, rim) = if active {
            (top, bottom, rim)
        } else {
            (0xdcdde0, 0xf2f2f5, 0xbec0c5)
        };
        let handle = handle.clone();
        controls = controls.child(
            row()
                .id(labels[i])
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
                                .group_hover("lights", move |s| {
                                    s.opacity(if over_window { 1. } else { 0. })
                                })
                                .child(svg().data(symbol).size_full().text_color(rgba(0x18181abf))),
                        ),
                )
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, w, cx| handle(action, w, cx)),
        );
    }
    row()
        .ml(px(15.))
        .h(px(52.))
        .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
        .child(controls)
}

/// Application-level Command shortcuts. Physical Control stays with the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandAction {
    Copy,
    Paste,
    Clear,
    CloseWindow,
    QuitApplication,
}

impl CommandAction {
    pub const BINDINGS: [(&'static str, Self); 5] = [
        ("c", Self::Copy),
        ("v", Self::Paste),
        ("k", Self::Clear),
        ("w", Self::CloseWindow),
        ("q", Self::QuitApplication),
    ];

    pub fn resolve(k: &Keystroke) -> Option<Self> {
        let m = k.modifiers;
        if !m.platform || m.control || m.alt || m.shift {
            return None;
        }
        Self::BINDINGS
            .iter()
            .find(|(key, _)| k.key == *key)
            .map(|(_, action)| *action)
    }
}
