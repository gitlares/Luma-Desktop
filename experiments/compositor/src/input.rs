use super::*;
use smithay::{
    backend::input::{AxisSource, ButtonState, KeyState},
    input::{
        keyboard::{ModifiersState, keysyms::*},
        pointer::{ButtonEvent, MotionEvent},
    },
};

// Button mask bits and their evdev codes.
const BUTTONS: [(u8, u32); 3] = [(1, 272), (2, 274), (4, 273)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Shortcut {
    Desktop(isize, bool),
    Switch(bool),
    Cancel,
    NextWindow,
    Search,
    Lock,
    Minimize,
    Close,
    Full,
    Hide,
    Quit,
    Console(i32),
}
#[allow(non_upper_case_globals)] // XKB names, e.g. KEY_Tab
fn shortcut(m: &ModifiersState, sym: u32) -> Option<Shortcut> {
    if !cfg!(feature = "vulkan-lab")
        && m.ctrl
        && m.logo
        && !m.alt
        && !m.shift
        && !m.iso_level3_shift
        && matches!(sym, KEY_q | KEY_Q)
    {
        return Some(Shortcut::Lock);
    }
    // XKB resolves Control + Option + F1-F12. The kernel ignores it while we own the seat.
    if m.ctrl && m.alt && (KEY_XF86Switch_VT_1..=KEY_XF86Switch_VT_12).contains(&sym) {
        return Some(Shortcut::Console((sym - KEY_XF86Switch_VT_1 + 1) as i32));
    }
    if m.ctrl && !m.logo && !m.alt && !m.iso_level3_shift {
        return match sym {
            KEY_Left => Some(Shortcut::Desktop(-1, m.shift)),
            KEY_Right => Some(Shortcut::Desktop(1, m.shift)),
            _ => None,
        };
    }
    if m.logo && !m.alt && !m.ctrl && matches!(sym, KEY_Tab | KEY_ISO_Left_Tab) {
        return Some(Shortcut::Switch(m.shift));
    }
    if !m.logo || m.alt || m.shift {
        return None;
    }
    if m.ctrl {
        return (sym == KEY_f).then_some(Shortcut::Full);
    }
    match sym {
        KEY_space if !m.iso_level3_shift => Some(Shortcut::Search),
        KEY_grave => Some(Shortcut::NextWindow),
        KEY_w => Some(Shortcut::Close),
        KEY_m => Some(Shortcut::Minimize),
        KEY_h => Some(Shortcut::Hide),
        KEY_q => Some(Shortcut::Quit),
        _ => None,
    }
}
pub(super) fn greeter() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LUMA_GREETER").is_some())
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
// The order is frozen for the entire Command hold. Only release changes focus.
pub(super) struct Cycle<T> {
    items: Vec<T>,
    selected: usize,
}
impl<T> Cycle<T> {
    fn step(&mut self, back: bool) {
        let n = self.items.len();
        self.selected = (self.selected + if back { n - 1 } else { 1 }) % n;
    }
}
impl App {
    pub(super) fn cancel_cycle(&mut self) {
        if self.cycle.take().is_some() {
            self.notify_panel("cancel-cycle");
        }
    }
    fn step_cycle(&mut self, back: bool) {
        if self.cycle.is_none() {
            let mut items = Vec::new();
            for w in self
                .current
                .space
                .elements()
                .rev()
                .filter(|w| shown(w))
                .chain(self.current.hidden.iter().rev().map(|p| &p.0))
            {
                if !items.iter().any(|a| same_app(a, w)) {
                    items.push(w.clone());
                }
            }
            if items.is_empty() {
                return;
            }
            self.cycle = Some(Cycle { items, selected: 0 });
        }
        let cycle = self.cycle.as_mut().unwrap();
        cycle.step(back);
        let mut message = format!("cycle {} ", cycle.selected);
        for w in cycle.items.iter().take(12) {
            message.push(match app_id(w).as_str() {
                "org.luma.Finder" => 'F',
                "org.luma.Notes" => 'N',
                "org.gnome.Calculator" => 'C',
                "org.luma.Settings" => 'S',
                s if s.contains("Ptyxis") || s.contains("Terminal") => 'T',
                _ => 'A',
            });
        }
        self.notify_panel(&message);
    }
    fn finish_cycle(&mut self) {
        if let Some(cycle) = self.cycle.take() {
            self.notify_panel("cancel-cycle");
            let w = &cycle.items[cycle.selected];
            if let Some(i) = self.current.hidden.iter().position(|p| &p.0 == w) {
                self.restore(i)
            } else if self.current.space.element_location(w).is_some() {
                self.focus(Some(w.clone()));
            }
        }
    }
    pub(super) fn execute(&mut self, action: Shortcut) {
        if action == Shortcut::Lock {
            self.lock_screen(0);
            return;
        }
        if let Shortcut::Switch(back) = action {
            self.step_cycle(back);
            return;
        }
        self.cancel_cycle();
        if action == Shortcut::Search {
            self.desktop_command("search");
            return;
        }
        if let Shortcut::Desktop(delta, carry) = action {
            self.adjacent(delta, carry);
            return;
        }
        let Some(w) = self.front() else { return };
        match action {
            Shortcut::Lock
            | Shortcut::Search
            | Shortcut::Desktop(..)
            | Shortcut::Switch(_)
            | Shortcut::Console(_) => unreachable!(),
            Shortcut::Cancel => (),
            Shortcut::NextWindow => {
                let next = self
                    .current
                    .space
                    .elements()
                    .rev()
                    .find(|o| {
                        **o != w && shown(o) && same_app(&w, o) && self.current.target(o) != w
                    })
                    .cloned();
                if let Some(other) = next {
                    self.focus(Some(other))
                }
            }
            Shortcut::Close => top(&w).send_close(),
            Shortcut::Minimize => self.hide(w),
            Shortcut::Full => self.toggle_fullscreen(w),
            Shortcut::Hide | Shortcut::Quit => {
                let targets: Vec<_> = self
                    .current
                    .space
                    .elements()
                    .filter(|a| **a == w || same_app(&w, a))
                    .cloned()
                    .collect();
                if action == Shortcut::Quit {
                    // A polite close request only. Never terminate a client process.
                    for win in targets.iter().chain(
                        self.current
                            .hidden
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
    /// Type a Command shortcut for the focused window, as the Edit menu of its app.
    /// A real key press also gives the client the serial that the clipboard requires.
    /// An uppercase letter adds Shift.
    pub(super) fn type_command(&mut self, letter: &str) {
        // Letters, and the digits and brackets that menus use. Each is its own keysym.
        let Some(letter) = letter
            .chars()
            .next()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '[' | ']' | ','))
        else {
            return;
        };
        let keyboard = self.seat.get_keyboard().unwrap();
        // Never mix with keys the person is holding.
        if !keyboard.pressed_keys().is_empty() {
            return;
        }
        let mut syms = vec![KEY_Super_L];
        if letter.is_ascii_uppercase() {
            syms.push(KEY_Shift_L);
        }
        syms.push(letter.to_ascii_lowercase() as u32);
        // Look each key up, since profiles and layouts move them.
        let keys: Option<Vec<u32>> = keyboard.with_xkb_state(self, |context| {
            let xkb = context.xkb().lock().unwrap();
            let layout = xkb.active_layout();
            let code = |wanted: &u32| {
                (9..=255u32).find(|&code| {
                    xkb.raw_syms_for_key_in_layout(code.into(), layout)
                        .iter()
                        .any(|sym| sym.raw() == *wanted)
                })
            };
            syms.iter().map(code).collect()
        });
        let Some(keys) = keys else {
            eprintln!("Luma: the keyboard layout cannot type Command + {letter}");
            return;
        };
        for &key in &keys {
            self.key(key, true, 0);
        }
        for &key in keys.iter().rev() {
            self.key(key, false, 0);
        }
    }
    /// Returns the virtual terminal requested by this key. Only the seat owner can switch.
    pub(super) fn key(&mut self, code: u32, pressed: bool, time: u32) -> Option<i32> {
        if self.lock.is_some() {
            return None;
        }
        if !(8..=255).contains(&code) {
            return None;
        }
        if let Some(action) = self
            .media
            .event(code - 8, pressed, std::time::Instant::now())
        {
            if let Some(message) = action {
                self.notify_panel(message);
            }
            return None;
        }
        let state = if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        };
        let serial = SERIAL_COUNTER.next_serial();
        let result = self.seat.get_keyboard().unwrap().input(
            self,
            code.into(),
            state,
            serial,
            time,
            |app, m, k| {
                if let Some(i) = app.down.iter().position(|&v| v == code) {
                    if !pressed {
                        app.down.swap_remove(i);
                    }
                    return FilterResult::Intercept(None);
                }
                if pressed {
                    // Leaving must work even while a popup or the switcher owns the keyboard.
                    if let Some(action @ (Shortcut::Console(_) | Shortcut::Lock)) =
                        shortcut(m, k.modified_sym().raw())
                    {
                        app.down.push(code);
                        // Nobody has logged in yet, so there is nothing to lock.
                        let idle = greeter() && action == Shortcut::Lock;
                        return FilterResult::Intercept((!idle).then_some(action));
                    }
                    // The login screen has no windows to manage.
                    if greeter() {
                        app.desktops.last_press = Some(serial);
                        return FilterResult::Forward;
                    }
                    if app.resizing() && k.modified_sym().raw() == KEY_Escape {
                        app.abort_resize();
                        app.down.push(code);
                        return FilterResult::Intercept(None);
                    }
                    if app.cycle.is_some() && k.modified_sym().raw() == KEY_Escape {
                        app.down.push(code);
                        return FilterResult::Intercept(Some(Shortcut::Cancel));
                    }
                    if app.desktops.panel_menu && k.modified_sym().raw() == KEY_Escape {
                        app.notify_panel("dismiss");
                        app.desktops.panel_menu = false;
                        app.down.push(code);
                        return FilterResult::Intercept(None);
                    }
                    // The focused window keeps the keyboard focus while the panel searches.
                    // Shortcuts with modifiers keep their owner.
                    if app.desktops.panel_menu
                        && app.desktops.menu_search
                        && !(m.ctrl || m.alt || m.logo)
                    {
                        let typed = match k.modified_sym().raw() {
                            KEY_BackSpace => Some("BackSpace".into()),
                            KEY_Return | KEY_KP_Enter => Some("Return".into()),
                            KEY_Up => Some("Up".into()),
                            KEY_Down => Some("Down".into()),
                            _ => k
                                .modified_sym()
                                .key_char()
                                .filter(|c| !c.is_control())
                                .map(String::from),
                        };
                        if let Some(key) = typed {
                            app.notify_panel(&format!("menu-key {key}"));
                            app.down.push(code);
                            return FilterResult::Intercept(None);
                        }
                    }
                    if app.desktops.grab.as_ref().is_some_and(|g| !g.has_ended()) {
                        app.desktops.last_press = Some(serial);
                        return FilterResult::Forward;
                    }
                    if app.forward_edit(&k, *m, time) {
                        app.down.push(code);
                        return FilterResult::Intercept(None);
                    }
                    // Trazo reviews unsaved work across all Spaces before closing any window.
                    if let Some(action) = shortcut(m, k.modified_sym().raw()) {
                        if action == Shortcut::Quit
                            && app.front().is_some_and(|w| app_id(&w) == "org.luma.Trazo")
                        {
                            return FilterResult::Forward;
                        }
                        app.down.push(code);
                        return FilterResult::Intercept(Some(action));
                    }
                }
                if pressed {
                    app.desktops.last_press = Some(serial);
                }
                FilterResult::Forward
            },
        );
        match result {
            Some(Some(Shortcut::Console(vt))) => return Some(vt),
            Some(Some(action)) => self.execute(action),
            _ => {}
        }
        if pressed && let Some(w) = self.front() {
            self.expect_reply(&w);
        }
        if !pressed
            && self.cycle.is_some()
            && !self.seat.get_keyboard().unwrap().modifier_state().logo
        {
            self.finish_cycle();
        }
        None
    }
    /// Forget held input before losing the seat. Its releases will never reach us.
    /// Focus leaves first so clients see neither a stray release nor a completed click.
    pub(super) fn suspend_input(&mut self, time: u32) {
        self.media = Default::default();
        self.cancel_gestures(time);
        self.cancel_cycle();
        self.dismiss_popups();
        self.cancel_resize();
        self.drag = None;
        self.move_button = false;
        let keyboard = self.seat.get_keyboard().unwrap();
        keyboard.set_focus(self, None, SERIAL_COUNTER.next_serial());
        for key in keyboard.pressed_keys() {
            self.key(key.raw(), false, time);
        }
        self.down.clear();
        let ptr = self.seat.get_pointer().unwrap();
        ptr.unset_grab(self, SERIAL_COUNTER.next_serial(), time);
        let motion = MotionEvent {
            location: self.pointer,
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        ptr.motion(self, None, &motion);
        for (bit, button) in BUTTONS {
            if self.buttons & bit != 0 {
                let event = ButtonEvent {
                    serial: SERIAL_COUNTER.next_serial(),
                    time,
                    button,
                    state: ButtonState::Released,
                };
                ptr.button(self, &event);
            }
        }
        ptr.frame(self);
        self.buttons = 0;
    }
    pub(super) fn resume_input(&mut self) {
        self.focus(self.front());
        self.refresh_pointer();
    }
    pub(super) fn hit(&self) -> (Option<(WlSurface, Point<f64, Logical>)>, Option<Window>) {
        let p = self.pointer;
        if let Some(w) = self.full_in(self.under_pointer()) {
            let space = &self.current.space;
            for o in space.elements().rev() {
                if o != w && !dialogs::belongs(o, w) {
                    continue;
                }
                let at = space.element_location(o).unwrap() - o.geometry().loc;
                if let Some((s, pos)) = o.surface_under(p - at.to_f64(), WindowSurfaceType::ALL) {
                    return (Some((s, (pos + at).to_f64())), Some(o.clone()));
                }
            }
            return (None, Some(w.clone()));
        }
        let map = layer_map_for_output(&self.output);
        for kind in [Layer::Overlay, Layer::Top] {
            if let Some(l) = map.layer_under(kind, p) {
                if let Some(r) = map.layer_geometry(l) {
                    if l.namespace().starts_with("luma-dock") {
                        if l.namespace().ends_with("-auto") && !self.desktops.dock_visible {
                            continue;
                        }
                        // surface_under honors the committed Wayland input region,
                        // including enlarged icons above the frosted shelf.
                    }
                    if let Some((s, offset)) =
                        l.surface_under(p - r.loc.to_f64(), WindowSurfaceType::ALL)
                    {
                        return (Some((s, (offset + r.loc).to_f64())), None);
                    }
                }
            }
        }
        if let Some((w, pos)) = self.current.space.element_under(p) {
            let hit = w
                .surface_under(p - pos.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, o)| (s, (pos + o).to_f64()));
            return (hit, Some(w.clone()));
        }
        // Desktop icons live under every window.
        if let Some(l) = map.layer_under(Layer::Bottom, p)
            && let Some(r) = map.layer_geometry(l)
            && let Some((s, offset)) = l.surface_under(p - r.loc.to_f64(), WindowSurfaceType::ALL)
        {
            return (Some((s, (offset + r.loc).to_f64())), None);
        }
        (None, None)
    }
    /// An application released over the Dock is kept there; over the bare
    /// desktop it gets an icon. Anywhere else nothing happens.
    pub(super) fn drop_application(&mut self, app: &str) {
        let Some((id, file)) = app.split_once('\t') else {
            return;
        };
        let map = layer_map_for_output(&self.output);
        let top = map.layer_under(Layer::Top, self.pointer);
        let message = match top {
            Some(l) if l.namespace().starts_with("luma-dock") => format!("pin {id}"),
            Some(_) => return,
            None if self.current.space.element_under(self.pointer).is_none() => {
                format!("place {file}")
            }
            None => return,
        };
        drop(map);
        self.notify_panel(&message);
    }
    pub(super) fn refresh_pointer(&mut self) {
        if self.lock.is_some() {
            return;
        }
        let ptr = self.seat.get_pointer().unwrap();
        let event = MotionEvent {
            location: self.pointer,
            serial: SERIAL_COUNTER.next_serial(),
            time: 0,
        };
        let (target, window) = self.hit();
        if !self.resizing() {
            self.resize_edge = window
                .as_ref()
                .map_or(0, |w| self.border(w, target.as_ref().map(|t| &t.0)));
        }
        ptr.motion(self, target, &event);
        ptr.frame(self);
    }
    fn reveal_dock(&mut self) {
        let map = layer_map_for_output(&self.output);
        let Some(layer) = map
            .layers()
            .find(|l| l.namespace().starts_with("luma-dock") && l.namespace().ends_with("-auto"))
        else {
            self.desktops.dock_visible = false;
            return;
        };
        let Some(r) = map.layer_geometry(layer) else {
            return;
        };
        let local = self.pointer - r.loc.to_f64();
        let (distance, along, long, depth) = if layer.namespace().contains("left") {
            (local.x, local.y, r.size.h, r.size.w)
        } else if layer.namespace().contains("right") {
            (r.size.w as f64 - local.x, local.y, r.size.h, r.size.w)
        } else {
            (r.size.h as f64 - local.y, local.x, r.size.w, r.size.h)
        };
        let threshold = if self.desktops.dock_visible {
            (depth - dock_layout::HEADROOM + 16
                - if layer.namespace().contains("left") || layer.namespace().contains("right") {
                    dock_layout::SIDE_LABEL
                } else {
                    0
                }) as f64
        } else {
            2.
        };
        // Enlarged icons and their labels rise above the shelf. The Dock stays while
        // the pointer is anywhere in the input region it committed for them.
        let held = self.desktops.dock_visible
            && layer.surface_under(local, WindowSurfaceType::ALL).is_some();
        let near = distance <= threshold && (0.0..long as f64).contains(&along);
        let free = self.full_in(self.rects()[0]).is_none();
        let show = free && (near || held);
        if show != self.desktops.dock_visible {
            self.desktops.dock_visible = show;
            self.notify_panel(if show { "dock-show" } else { "dock-hide" });
            self.dirty = true
        }
    }
    pub(super) fn begin_move(&mut self, w: Window, start: Pt) {
        if let Some(loc) = self.current.space.element_location(&w) {
            self.cancel_resize();
            self.drag = Some((w, loc - start));
            self.move_drag();
        }
    }
    fn move_drag(&mut self) {
        if let Some((w, delta)) = self.drag.clone() {
            let mut loc = self.pointer.to_i32_round() + delta;
            let room = self.under_pointer();
            let (x, y) = (room.loc.x, room.loc.y);
            let top = if (x, y) == (0, 0) { surfaces::BAR } else { y };
            loc.y = loc.y.clamp(top, y + room.size.h - 50);
            loc.x = loc
                .x
                .clamp(x + 40 - w.geometry().size.w, x + room.size.w - 40);
            self.current.space.map_element(w.clone(), loc, true);
            self.current.raise(&w);
            self.dirty = true;
        }
    }
    /// A position in pixels of the main display, from a viewer or a test.
    pub(super) fn mouse_at(&mut self, x: u16, y: u16, mask: u8, time: u32) {
        let at = (f64::from(x) / self.scale, f64::from(y) / self.scale);
        self.mouse(at.into(), mask, time);
    }
    /// Movement of a physical pointer, in pixels of the display it is on.
    #[cfg(feature = "monitor")]
    pub(super) fn move_pointer(&mut self, dx: f64, dy: f64) {
        let views = self.views();
        let on = views
            .iter()
            .find(|v| v.rect.to_f64().contains(self.pointer));
        let scale = on.map_or(self.scale, |v| v.scale);
        let rects: Vec<_> = views.iter().map(|v| v.rect).collect();
        let to = self.pointer + Point::from((dx / scale, dy / scale));
        self.pointer = heads::confine(to, &rects);
    }
    pub(super) fn mouse(&mut self, at: Point<f64, Logical>, mask: u8, time: u32) {
        self.pointer = at;
        self.pointer_moved();
        let ptr = self.seat.get_pointer().unwrap();
        if self.drag.is_some() {
            self.move_drag();
            if mask & 1 == 0 {
                self.drag = None;
            }
        }
        self.update_resize(mask & 1 == 0);
        // Keep both halves of a compositor-owned drag out of the client.
        if self.move_button {
            self.buttons = mask;
            if mask & 7 == 0 {
                self.move_button = false;
                self.refresh_pointer();
            }
            return;
        }
        self.reveal_dock();
        let (target, mut window) = self.hit();
        if !self.resizing() {
            if target.is_none() && window.is_none() && mask & 7 <= 1 {
                window = self
                    .current
                    .space
                    .elements()
                    .rev()
                    .find(|w| self.border(w, None) != 0)
                    .cloned();
            }
            self.resize_edge = if ptr.is_grabbed() {
                0
            } else {
                window
                    .as_ref()
                    .map_or(0, |w| self.border(w, target.as_ref().map(|t| &t.0)))
            };
        }
        if let Some(w) = &window {
            self.expect_reply(w);
        }
        let motion = MotionEvent {
            location: self.pointer,
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        ptr.motion(self, target, &motion);
        if mask & 7 != 0 && self.buttons & 7 == 0 && self.desktops.grab.is_none() {
            if self.desktops.panel_menu
                && (window.is_some()
                    || ptr.current_focus().is_none()
                    || !layer_map_for_output(&self.output)
                        .layer_under(Layer::Top, self.pointer)
                        .is_some_and(|layer| layer.namespace() == "luma-panel"))
            {
                self.notify_panel("dismiss");
                self.desktops.panel_menu = false;
            }
            let desktop = layer_map_for_output(&self.output)
                .layer_under(Layer::Bottom, self.pointer)
                .is_some_and(|layer| layer.namespace() == "luma-desktop");
            if window.is_none()
                && (ptr.current_focus().is_none() || desktop)
                && let Some(w) = self
                    .front()
                    .filter(|w| app_id(w) == "org.luma.Applications")
            {
                top(&w).send_close();
            }
            if let Some(w) = window {
                let mods = self.seat.get_keyboard().unwrap().modifier_state();
                if mask == 1
                    && self.resize_edge != 0
                    && !mods.logo
                    && !mods.ctrl
                    && !mods.alt
                    && !mods.shift
                    && self.begin_resize(w.clone(), self.pointer.to_i32_round(), self.resize_edge)
                {
                    self.focus(Some(w));
                    self.buttons = mask;
                    self.move_button = true;
                    ptr.frame(self);
                    return;
                }
                if mask == 1
                    && mods.logo
                    && mods.ctrl
                    && !mods.alt
                    && !mods.shift
                    && !mods.iso_level3_shift
                    && self.current.full.is_none()
                    && !ptr.is_grabbed()
                    && app_id(&w) != "org.luma.Applications"
                {
                    self.focus(Some(w.clone()));
                    self.begin_move(w, self.pointer.to_i32_round());
                    self.buttons = mask;
                    self.move_button = true;
                    ptr.frame(self);
                    return;
                }
                self.focus(Some(w))
            }
        }
        for (bit, button) in BUTTONS {
            if (mask ^ self.buttons) & bit != 0 {
                let state = if mask & bit != 0 {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                };
                let serial = SERIAL_COUNTER.next_serial();
                if state == ButtonState::Pressed {
                    self.desktops.last_press = Some(serial);
                }
                ptr.button(
                    self,
                    &ButtonEvent {
                        serial,
                        time,
                        button,
                        state,
                    },
                );
            }
        }
        let before = std::mem::replace(&mut self.buttons, mask);
        ptr.frame(self);
        // Wheel notches from a viewer or a test, sent as they are.
        for (bit, notch) in [(8, -1), (16, 1)] {
            if mask & bit != 0 && before & bit == 0 {
                let scroll = gestures::Scroll {
                    source: AxisSource::Wheel,
                    amount: (0., f64::from(notch) * 15.),
                    v120: Some((0, notch * 120)),
                    stop: (false, false),
                };
                self.send_scroll(scroll, false, time);
            }
        }
    }
    pub(super) fn message(&mut self, s: &str, time: u32) {
        let mut it = s.split_whitespace();
        match it.next() {
            Some("reset") => {
                self.media = Default::default();
                self.cancel_cycle();
                for key in self.seat.get_keyboard().unwrap().pressed_keys() {
                    self.key(key.raw(), false, time);
                }
                self.cancel_resize();
                self.mouse_at(0, 0, 0, time);
            }
            Some("key") => {
                if let (Some(c), Some(v)) = (it.next().and_then(|v| v.parse().ok()), it.next()) {
                    if let Some(lock) = self.lock.as_mut() {
                        lock.key(c, v == "1");
                    } else {
                        self.key(c, v == "1", time);
                    }
                }
            }
            // Virtual stand-ins for losing and regaining the seat.
            Some("seat-pause") => self.suspend_input(time),
            Some("seat-resume") => self.resume_input(),
            Some("pointer") => {
                if let (Some(x), Some(y), Some(m)) = (
                    it.next().and_then(|v| v.parse().ok()),
                    it.next().and_then(|v| v.parse().ok()),
                    it.next().and_then(|v| v.parse().ok()),
                ) {
                    self.mouse_at(x, y, m, time)
                }
            }
            _ => {
                if !self.pretend(s, time) {
                    self.control(s)
                }
            }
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
    assert_eq!(shortcut(&cmd, KEY_space), Some(Shortcut::Search));
    assert_eq!(shortcut(&ctrl, KEY_space), None);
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

#[test]
fn desktop_keys_are_exact() {
    let ctrl = ModifiersState {
        ctrl: true,
        ..Default::default()
    };
    assert_eq!(
        shortcut(&ctrl, KEY_Right),
        Some(Shortcut::Desktop(1, false))
    );
    assert_eq!(
        shortcut(
            &ModifiersState {
                shift: true,
                ..ctrl
            },
            KEY_Left
        ),
        Some(Shortcut::Desktop(-1, true))
    );
    assert_eq!(
        shortcut(&ModifiersState { alt: true, ..ctrl }, KEY_Left),
        None
    );
    assert_eq!(
        shortcut(&ModifiersState { logo: true, ..ctrl }, KEY_Right),
        None
    );
    assert_eq!(shortcut(&ModifiersState::default(), KEY_Right), None);
}

#[test]
fn command_tab_preserves_order_until_release() {
    let mut cycle = Cycle {
        items: vec!["Terminal", "Calculator", "Notes"],
        selected: 0,
    };
    cycle.step(false);
    assert_eq!(cycle.items[cycle.selected], "Calculator");
    cycle.step(false);
    assert_eq!(cycle.items[cycle.selected], "Notes");
    cycle.step(false);
    assert_eq!(cycle.items[cycle.selected], "Terminal");
    cycle.step(true);
    assert_eq!(cycle.items[cycle.selected], "Notes");
    assert_eq!(cycle.items, ["Terminal", "Calculator", "Notes"]);
}

#[test]
fn console_switch_is_exact_and_covers_every_terminal() {
    let mods = ModifiersState {
        ctrl: true,
        alt: true,
        ..Default::default()
    };
    assert_eq!(
        shortcut(&mods, KEY_XF86Switch_VT_1),
        Some(Shortcut::Console(1))
    );
    assert_eq!(
        shortcut(&mods, KEY_XF86Switch_VT_12),
        Some(Shortcut::Console(12))
    );
    for m in [
        ModifiersState::default(),
        ModifiersState { alt: false, ..mods },
        ModifiersState {
            ctrl: false,
            ..mods
        },
    ] {
        assert_eq!(shortcut(&m, KEY_XF86Switch_VT_7), None);
    }
    assert_eq!(shortcut(&mods, KEY_F1), None);
    assert_eq!(shortcut(&ModifiersState::default(), KEY_F1), None);
}

#[test]
#[cfg(not(feature = "vulkan-lab"))]
fn lock_requires_control_command_q() {
    let lock = ModifiersState {
        ctrl: true,
        logo: true,
        ..Default::default()
    };
    assert_eq!(shortcut(&lock, KEY_q), Some(Shortcut::Lock));
    assert_eq!(shortcut(&lock, KEY_Q), Some(Shortcut::Lock));
    for other in [
        ModifiersState {
            shift: true,
            ..lock
        },
        ModifiersState { alt: true, ..lock },
        ModifiersState {
            logo: false,
            ..lock
        },
        ModifiersState {
            ctrl: false,
            ..lock
        },
    ] {
        assert_ne!(shortcut(&other, KEY_q), Some(Shortcut::Lock));
    }
}
