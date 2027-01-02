//! The active workspace alone owns the output. No saved frames or extra render targets.
use super::*;
use smithay::desktop::{PopupGrab, PopupUngrabStrategy};
pub(super) const LIMIT: usize = 6;

#[derive(Default)]
pub(super) struct Workspace {
    pub space: Space<Window>,
    pub hidden: Vec<(Window, Pt)>,
    pub full: Option<(Window, Pt, smithay::utils::Size<i32, Logical>)>,
    pub active: Option<Window>,
}
impl Workspace {
    fn has(&self, id: &str) -> bool {
        self.space.elements().any(|w| app_id(w) == id)
            || self.hidden.iter().any(|(w, _)| app_id(w) == id)
    }
    pub fn remove(&mut self, s: &ToplevelSurface) {
        let w = self.space.elements().find(|w| top(w) == s).cloned();
        if let Some(w) = w {
            self.space.unmap_elem(&w);
        }
        self.hidden.retain(|(w, _)| top(w) != s);
        if self.active.as_ref().is_some_and(|w| top(w) == s) {
            self.active = None;
        }
        if self.full.as_ref().is_some_and(|f| top(&f.0) == s) {
            self.full = None;
        }
    }
}
pub(super) struct Desktops {
    // The active slot is empty while its workspace is mapped on the seat.
    slots: Vec<Workspace>,
    index: usize,
    pub grab: Option<PopupGrab<App>>,
    pub last_press: Option<Serial>,
    pub panel_menu: bool,
    /// The menu bar's search field takes typing while it is open.
    pub menu_search: bool,
    pub dock_visible: bool,
    /// Pinned apps last written for the launcher to reopen after a failure.
    saved: Option<String>,
}
impl Default for Desktops {
    fn default() -> Self {
        Self {
            slots: vec![Workspace::default(), Workspace::default()],
            index: 0,
            grab: None,
            last_press: None,
            panel_menu: false,
            menu_search: false,
            dock_visible: false,
            saved: None,
        }
    }
}
impl Desktops {
    /// The desktop next to the current one, to its right when `delta` is 1.
    pub fn beside(&self, delta: isize) -> Option<&Workspace> {
        neighbor(self.index, self.slots.len(), delta).map(|i| &self.slots[i])
    }
    /// Goes through the desktops out of view.
    pub fn each(&mut self, change: impl FnMut(&mut Workspace)) {
        self.slots.iter_mut().for_each(change);
    }
    /// Takes a dialog whose parent is on a desktop out of view.
    pub fn adopt(&mut self, w: &Window) -> bool {
        let mut slots = self.slots.iter_mut();
        let owner = slots.find(|ws| ws.space.elements().any(|o| dialogs::belongs(w, o)));
        if let Some(ws) = owner {
            ws.space.map_element(w.clone(), (42, 70), false);
            return true;
        }
        false
    }
}
fn neighbor(index: usize, total: usize, delta: isize) -> Option<usize> {
    index.checked_add_signed(delta).filter(|&next| next < total)
}
impl App {
    pub(super) fn notify_panel(&self, message: &str) {
        let _ = self
            .sender
            .send_to(message.as_bytes(), self.runtime.join("luma-panel"));
    }
    pub(super) fn publish(&mut self) {
        self.desktops.panel_menu = false;
        let id = self.front().map(|w| app_id(&w)).unwrap_or_default();
        let focus = match id.as_str() {
            "org.luma.Finder" => "finder",
            "org.luma.Notes" => "notes",
            "org.gnome.Calculator" => "calculator",
            "org.luma.Settings" => "settings",
            "org.luma.Terminal"
            | "org.gnome.Ptyxis"
            | "org.gnome.Terminal"
            | "org.gnome.Terminal-server"
            | "org.gnome.Ptyxis.Devel" => "terminal",
            _ => "other",
        };
        let mut opened = String::with_capacity(dock_layout::PINS.len());
        for (code, id) in dock_layout::PINS {
            if self.current.has(id) || self.desktops.slots.iter().any(|s| s.has(id)) {
                opened.push(code);
            }
        }
        if self.desktops.saved.as_ref() != Some(&opened)
            && std::fs::write(self.runtime.join("open-apps"), &opened).is_ok()
        {
            self.desktops.saved = Some(opened.clone());
        }
        let mut others = Vec::new();
        for ws in std::iter::once(&self.current).chain(&self.desktops.slots) {
            for w in ws.space.elements().chain(ws.hidden.iter().map(|(w, _)| w)) {
                let key = app_id(w);
                if others.len() < dock_layout::MAX_ITEMS
                    && dock_layout::valid_id(&key)
                    && !dock_layout::PINS.iter().any(|p| p.1 == key)
                    && !others.contains(&key)
                {
                    others.push(key);
                }
            }
        }
        others.sort_unstable();
        let front = if others.contains(&id) {
            id.as_str()
        } else {
            "-"
        };
        self.notify_panel(&format!(
            "state {} {} {focus} -{opened} {front} {}",
            self.desktops.index + 1,
            self.desktops.slots.len(),
            others.join(" ")
        ));
        self.publish_menu();
    }
    pub(super) fn dismiss_popups(&mut self) {
        if let Some(mut grab) = self.desktops.grab.take() {
            grab.ungrab(PopupUngrabStrategy::All);
            let keyboard = self.seat.get_keyboard().unwrap();
            keyboard.unset_grab(self);
            self.seat
                .get_pointer()
                .unwrap()
                .unset_grab(self, SERIAL_COUNTER.next_serial(), 0);
        }
    }
    pub(super) fn can_switch(&self) -> bool {
        self.buttons == 0 && self.drag.is_none()
    }
    pub(super) fn switch_to(&mut self, index: usize) {
        if index == self.desktops.index || index >= self.desktops.slots.len() || !self.can_switch()
        {
            return;
        }
        self.dismiss_popups();
        self.stop_slide();
        self.desktops.last_press = None;
        if let Some(w) = self.front() {
            w.set_activated(false);
            top(&w).send_pending_configure();
        }
        self.hide_outputs();
        self.current.space.refresh();
        let old = self.desktops.index;
        let next = std::mem::take(&mut self.desktops.slots[index]);
        self.desktops.slots[old] = std::mem::replace(&mut self.current, next);
        self.desktops.index = index;
        if std::env::var_os("LUMA_TIMING").is_some() {
            eprintln!("Desktop {}", index + 1);
        }
        self.show_outputs();
        self.current.space.refresh();
        self.focus(self.front());
        self.refresh_pointer();
    }
    pub(super) fn adjacent(&mut self, delta: isize, carry: bool) {
        if !self.can_switch() {
            return;
        }
        let Some(index) = neighbor(self.desktops.index, self.desktops.slots.len(), delta) else {
            return;
        };
        if carry {
            let Some(w) = self.front() else { return };
            if let Some((full, _, _)) = self.current.full.clone() {
                self.fullscreen(full, false)
            }
            for o in self.current.group(&w) {
                let pos = self.current.space.element_location(&o).unwrap();
                self.current.space.unmap_elem(&o);
                self.desktops.slots[index].space.map_element(o, pos, false);
            }
            self.desktops.slots[index].active = Some(w);
        }
        self.switch_to(index);
    }
    fn add_desktop(&mut self) {
        let n = self.desktops.slots.len();
        if self.can_switch() && n < LIMIT {
            self.desktops.slots.push(Workspace::default());
            self.switch_to(n);
        }
    }
    fn remove_desktop(&mut self) {
        let index = self.desktops.index;
        if !self.can_switch() || self.desktops.slots.len() == 1 {
            return;
        }
        if let Some((w, _, _)) = self.current.full.clone() {
            self.fullscreen(w, false)
        }
        self.switch_to(if index == 0 { 1 } else { index - 1 });
        let mut old = self.desktops.slots.remove(index);
        if index == 0 {
            self.desktops.index = 0;
        }
        let windows: Vec<_> = old.space.elements().cloned().collect();
        for w in windows {
            let pos = old.space.element_location(&w).unwrap();
            old.space.unmap_elem(&w);
            self.current.space.map_element(w, pos, true);
        }
        self.current.hidden.append(&mut old.hidden);
        self.focus(self.front());
        self.refresh_pointer();
    }
    pub(super) fn inactive_commit(&mut self, s: &WlSurface) -> bool {
        let rooms = self.rects();
        for ws in &mut self.desktops.slots {
            let w = ws.space.elements().find(|w| top(w).wl_surface() == s);
            if let Some(w) = w.cloned() {
                w.on_commit();
                if refresh_shown(&w) && shown(&w) {
                    ws.place(&w, &rooms);
                }
                if !top(&w).is_initial_configure_sent() {
                    top(&w).send_configure();
                }
                return true;
            }
        }
        false
    }
    pub(super) fn forget_inactive(&mut self, s: &ToplevelSurface) {
        for ws in &mut self.desktops.slots {
            ws.remove(s);
        }
    }
    fn activate_app(&mut self, id: &str) -> bool {
        if !self.current.has(id) {
            if let Some(i) = self.desktops.slots.iter().position(|ws| ws.has(id)) {
                self.switch_to(i);
            }
        }
        let target = self
            .current
            .space
            .elements()
            .rev()
            .find(|w| app_id(w) == id)
            .cloned();
        if let Some(w) = target {
            self.focus(Some(w));
            return true;
        }
        if let Some(i) = self
            .current
            .hidden
            .iter()
            .rposition(|(w, _)| app_id(w) == id)
        {
            self.restore(i);
            return true;
        }
        false
    }
    pub(super) fn desktop_command(&mut self, verb: &str) -> bool {
        if let Some(id) = verb
            .strip_prefix("activate ")
            .filter(|id| dock_layout::valid_id(id))
        {
            self.activate_app(id);
            return true;
        }
        if let Some((op, id)) = verb
            .strip_prefix("focused ")
            .and_then(|v| v.split_once(' '))
        {
            if let Some(w) = self
                .front()
                .filter(|w| dock_layout::valid_id(id) && app_id(w) == id)
            {
                match op {
                    "minimize" => self.hide(w),
                    "close" => top(&w).send_close(),
                    "fullscreen" => self.toggle_fullscreen(w),
                    "hide" => self.execute(input::Shortcut::Hide),
                    "quit" if id == "org.luma.Trazo" => self.type_command("q"),
                    "quit" => self.execute(input::Shortcut::Quit),
                    _ if op.starts_with("edit-") => self.type_command(&op[5..]),
                    _ => (),
                }
            }
            return true;
        }
        match verb {
            "status" => self.publish(),
            "preferences" => {
                self.notify_panel("preferences");
                let _ = self
                    .sender
                    .send_to(b"preferences", self.runtime.join("luma-notes"));
            }
            "network-changed" | "network-connected" | "network-failed" => self.notify_panel(verb),
            "settings" | "settings-network" => {
                if self.activate_app("org.luma.Settings") {
                    if verb == "settings-network" {
                        let _ = self
                            .sender
                            .send_to(b"network", self.runtime.join("luma-settings"));
                    }
                } else {
                    self.notify_panel(if verb == "settings" {
                        "launch-settings"
                    } else {
                        "launch-network"
                    });
                }
            }
            "menu-open" => self.desktops.panel_menu = true,
            "menu-close" => self.desktops.panel_menu = false,
            "menu-search" => self.desktops.menu_search = true,
            "menu-search-end" => self.desktops.menu_search = false,
            "desktop-add" => self.add_desktop(),
            "desktop-remove" => self.remove_desktop(),
            "desktop-left" => self.adjacent(-1, false),
            "desktop-right" => self.adjacent(1, false),
            "move-left" => self.adjacent(-1, true),
            "move-right" => self.adjacent(1, true),
            "show" => {
                if !self.activate_app("org.luma.Notes") {
                    self.notes_command("show")
                }
            }
            "applications" | "search" => {
                if let Some(w) = self
                    .front()
                    .filter(|w| app_id(w) == "org.luma.Applications")
                {
                    top(&w).send_close();
                } else if !self.activate_app("org.luma.Applications") {
                    self.notify_panel(if verb == "search" {
                        "launch-search"
                    } else {
                        "launch-applications"
                    });
                }
            }
            "finder" => {
                if !self.activate_app("org.luma.Finder") {
                    self.notify_panel("launch-finder")
                }
            }
            "terminal" => {
                if !self.activate_app("org.luma.Terminal") {
                    self.notify_panel("launch-terminal")
                }
            }
            "calculator" => {
                if !self.activate_app("org.gnome.Calculator") {
                    self.notify_panel("launch-calculator")
                }
            }
            "new" | "read" | "sidebar" => {
                if self.front().is_some_and(|w| app_id(&w) == "org.luma.Notes") {
                    self.notes_command(verb);
                }
            }
            _ => {
                let Some(n) = verb
                    .strip_prefix("desktop ")
                    .and_then(|s| s.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(1))
                else {
                    return false;
                };
                self.switch_to(n);
            }
        }
        true
    }
    fn notes_command(&self, action: &str) {
        if self
            .sender
            .send_to(action.as_bytes(), self.runtime.join("luma-notes"))
            .is_ok()
            || action != "show"
        {
            return;
        }
        // Wake the launcher's one-shot reader without ever blocking the input loop.
        use std::{
            io::Write,
            os::unix::fs::{FileTypeExt, OpenOptionsExt},
        };
        if let Ok(mut pipe) = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(self.runtime.join("start-notes"))
            && pipe.metadata().is_ok_and(|m| m.file_type().is_fifo())
        {
            let _ = pipe.write_all(b"show\n");
        }
    }
}
#[test]
fn neighbors_stop_at_boundaries() {
    assert_eq!(neighbor(0, 2, -1), None);
    assert_eq!(neighbor(0, 2, 1), Some(1));
    assert_eq!(neighbor(1, 2, 1), None);
    assert_eq!(neighbor(1, 2, -1), Some(0));
    assert_eq!(neighbor(0, 1, 1), None);
}
