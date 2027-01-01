use super::*;
use smithay::{
    backend::input::{Axis, AxisSource, ButtonState, KeyState},
    input::{
        keyboard::{ModifiersState, keysyms::*},
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shortcut {
    Switch,
    NextWindow,
    Minimize,
    Close,
    Full,
    Hide,
    Quit,
}
#[allow(non_upper_case_globals)] // XKB names, e.g. KEY_Tab
fn shortcut(m: &ModifiersState, sym: u32) -> Option<Shortcut> {
    if !m.logo || m.alt || m.shift {
        return None;
    }
    if m.ctrl {
        return (sym == KEY_f).then_some(Shortcut::Full);
    }
    match sym {
        KEY_Tab => Some(Shortcut::Switch),
        KEY_grave => Some(Shortcut::NextWindow),
        KEY_w => Some(Shortcut::Close),
        KEY_m => Some(Shortcut::Minimize),
        KEY_h => Some(Shortcut::Hide),
        KEY_q => Some(Shortcut::Quit),
        _ => None,
    }
}
fn same_app(a: &Window, b: &Window) -> bool {
    let id = app_id(a);
    !id.is_empty()
        && id == app_id(b)
        && top(a)
            .wl_surface()
            .id()
            .same_client_as(&top(b).wl_surface().id())
}
impl App {
    fn execute(&mut self, action: Shortcut) {
        if action == Shortcut::Switch
            && !self.hidden.is_empty()
            && self.space.elements().count() < 2
        {
            self.restore(self.hidden.len() - 1);
            return;
        }
        let Some(w) = self.front() else { return };
        match action {
            Shortcut::Switch | Shortcut::NextWindow => {
                let next = self
                    .space
                    .elements()
                    .rev()
                    .skip(1)
                    .find(|other| same_app(&w, other) == (action == Shortcut::NextWindow))
                    .cloned();
                if let Some(other) = next {
                    self.focus(Some(other))
                }
            }
            Shortcut::Close => top(&w).send_close(),
            Shortcut::Minimize => self.hide(w),
            Shortcut::Full => self.fullscreen(w, self.full.is_none()),
            Shortcut::Hide | Shortcut::Quit => {
                let targets: Vec<_> = self
                    .space
                    .elements()
                    .filter(|a| **a == w || same_app(&w, a))
                    .cloned()
                    .collect();
                if action == Shortcut::Quit {
                    // A polite close request only. Never terminate a client process.
                    for win in targets.iter().chain(
                        self.hidden
                            .iter()
                            .map(|pair| &pair.0)
                            .filter(|a| same_app(&w, a)),
                    ) {
                        top(win).send_close()
                    }
                } else {
                    for win in targets {
                        self.hide(win)
                    }
                }
            }
        }
    }
    pub(super) fn key(&mut self, code: u32, pressed: bool, time: u32) {
        if !(8..=255).contains(&code) {
            return;
        }
        let state = if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        };
        let result = self.seat.get_keyboard().unwrap().input(
            self,
            code.into(),
            state,
            SERIAL_COUNTER.next_serial(),
            time,
            |app, m, k| {
                if let Some(i) = app.down.iter().position(|&v| v == code) {
                    if !pressed {
                        app.down.swap_remove(i);
                    }
                    return FilterResult::Intercept(None);
                }
                if pressed {
                    if let Some(action) = shortcut(m, k.modified_sym().raw()) {
                        app.down.push(code);
                        return FilterResult::Intercept(Some(action));
                    }
                }
                FilterResult::Forward
            },
        );
        if let Some(Some(action)) = result {
            self.execute(action)
        }
    }
    fn hit(&self) -> (Option<(WlSurface, Point<f64, Logical>)>, Option<Window>) {
        let p = self.pointer;
        if let Some((w, _, _)) = &self.full {
            return (
                w.surface_under(p, WindowSurfaceType::ALL)
                    .map(|(s, pos)| (s, pos.to_f64())),
                Some(w.clone()),
            );
        }
        let map = layer_map_for_output(&self.output);
        for kind in [Layer::Overlay, Layer::Top] {
            if let Some(l) = map.layer_under(kind, p) {
                if let Some(r) = map.layer_geometry(l) {
                    if let Some((s, offset)) =
                        l.surface_under(p - r.loc.to_f64(), WindowSurfaceType::ALL)
                    {
                        return (Some((s, (offset + r.loc).to_f64())), None);
                    }
                }
            }
        }
        if let Some((w, pos)) = self.space.element_under(p) {
            let hit = w
                .surface_under(p - pos.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, o)| (s, (pos + o).to_f64()));
            return (hit, Some(w.clone()));
        }
        (None, None)
    }
    pub(super) fn mouse(&mut self, x: u16, y: u16, mask: u8, time: u32) {
        self.pointer = (f64::from(x) / self.scale, f64::from(y) / self.scale).into();
        let ptr = self.seat.get_pointer().unwrap();
        if let Some((w, delta)) = self.drag.clone() {
            let mut loc = self.pointer.to_i32_round() + delta;
            loc.y = loc.y.clamp(36, self.extent().h - 50);
            loc.x = loc.x.clamp(40 - w.geometry().size.w, self.extent().w - 40);
            self.space.map_element(w, loc, true);
            self.dirty = true;
            if mask & 1 == 0 {
                self.drag = None
            }
        }
        let (target, window) = self.hit();
        let motion = MotionEvent {
            location: self.pointer,
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        ptr.motion(self, target, &motion);
        if mask & 1 != 0 && self.buttons & 1 == 0 {
            if let Some(w) = window {
                self.focus(Some(w))
            }
        }
        for (bit, button) in [(1, 272), (2, 274), (4, 273)] {
            if (mask ^ self.buttons) & bit != 0 {
                let state = if mask & bit != 0 {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                };
                ptr.button(
                    self,
                    &ButtonEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time,
                        button,
                        state,
                    },
                );
            }
        }
        for (bit, value) in [(8, -1), (16, 1)] {
            if mask & bit != 0 && self.buttons & bit == 0 {
                ptr.axis(
                    self,
                    AxisFrame::new(time)
                        .source(AxisSource::Wheel)
                        .value(Axis::Vertical, value as f64 * 15.)
                        .v120(Axis::Vertical, value * 120),
                );
            }
        }
        self.buttons = mask;
        ptr.frame(self);
    }
    pub(super) fn message(&mut self, s: &str, time: u32) {
        let mut it = s.split_whitespace();
        match it.next() {
            Some("reset") => {
                for key in self.seat.get_keyboard().unwrap().pressed_keys() {
                    self.key(key.raw(), false, time)
                }
                self.mouse(0, 0, 0, time);
            }
            Some("key") => {
                if let (Some(c), Some(v)) = (it.next().and_then(|v| v.parse().ok()), it.next()) {
                    self.key(c, v == "1", time)
                }
            }
            Some("pointer") => {
                if let (Some(x), Some(y), Some(m)) = (
                    it.next().and_then(|v| v.parse().ok()),
                    it.next().and_then(|v| v.parse().ok()),
                    it.next().and_then(|v| v.parse().ok()),
                ) {
                    self.mouse(x, y, m, time)
                }
            }
            _ => self.control(s),
        }
    }
}

#[test]
fn shortcuts_keep_control_separate() {
    let cmd = ModifiersState {
        logo: true,
        ..Default::default()
    };
    let ctrl = ModifiersState {
        ctrl: true,
        ..Default::default()
    };
    assert_eq!(shortcut(&cmd, KEY_m), Some(Shortcut::Minimize));
    assert_eq!(shortcut(&ctrl, KEY_m), None);
    assert_eq!(shortcut(&cmd, KEY_c), None);
    assert_eq!(
        shortcut(&ModifiersState { ctrl: true, ..cmd }, KEY_f),
        Some(Shortcut::Full)
    );
}

#[test]
fn unix_control_sequences_are_never_desktop_commands() {
    let ctrl = ModifiersState {
        ctrl: true,
        ..Default::default()
    };
    for key in [KEY_c, KEY_d, KEY_z, KEY_l] {
        assert_eq!(shortcut(&ctrl, key), None);
    }
}
#[test]
fn editing_and_alternate_combinations_stay_with_the_client() {
    let cmd = ModifiersState {
        logo: true,
        ..Default::default()
    };
    for key in [KEY_c, KEY_x, KEY_v, KEY_z, KEY_a] {
        assert_eq!(shortcut(&cmd, key), None);
    }
    for mods in [
        ModifiersState { shift: true, ..cmd },
        ModifiersState { alt: true, ..cmd },
    ] {
        assert_eq!(shortcut(&mods, KEY_w), None);
        assert_eq!(shortcut(&mods, KEY_q), None);
    }
}
