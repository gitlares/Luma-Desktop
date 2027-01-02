//! Dialogs stay above the window they belong to, and the group hides and moves together.
use super::*;
use smithay::wayland::shell::xdg::dialog::XdgDialogHandler;

fn parent(s: &WlSurface) -> Option<WlSurface> {
    with_states(s, |s| {
        let data = s.data_map.get::<XdgToplevelSurfaceData>()?;
        data.lock().ok()?.parent.clone()
    })
    .filter(|p| p.is_alive())
}
fn ancestors(w: &Window) -> impl Iterator<Item = WlSurface> {
    std::iter::successors(parent(top(w).wl_surface()), parent)
}
pub(super) fn belongs(dialog: &Window, owner: &Window) -> bool {
    ancestors(dialog).any(|s| &s == top(owner).wl_surface())
}
pub(super) fn same_group(a: &Window, b: &Window) -> bool {
    let root = |w| {
        ancestors(w)
            .last()
            .unwrap_or_else(|| top(w).wl_surface().clone())
    };
    root(a) == root(b)
}
fn modal(w: &Window) -> bool {
    with_states(top(w).wl_surface(), |s| {
        s.data_map
            .get::<XdgToplevelSurfaceData>()
            .is_some_and(|d| d.lock().is_ok_and(|d| d.modal))
    })
}
impl Workspace {
    /// The window that owns the keyboard. Its dialogs may be drawn above it.
    pub fn front(&self) -> Option<Window> {
        let highest = self.space.elements().rev().find(|w| shown(w))?;
        let active = self.active.as_ref().filter(|a| {
            shown(a) && belongs(highest, a) && self.space.element_location(a).is_some()
        });
        Some(active.unwrap_or(highest).clone())
    }
    pub fn group(&self, w: &Window) -> Vec<Window> {
        let all = self.space.elements();
        all.filter(|o| same_group(o, w)).cloned().collect()
    }
    /// The window that hides, moves and fills the screen on behalf of a dialog.
    pub fn owner(&self, w: &Window) -> Window {
        let mut owner = w.clone();
        for s in ancestors(w) {
            if let Some(o) = self.space.elements().find(|o| top(o).wl_surface() == &s) {
                owner = o.clone();
            }
        }
        owner
    }
    /// An open modal dialog answers for the windows below it.
    pub fn target(&self, w: &Window) -> Window {
        let mut above = self.space.elements().rev();
        above
            .find(|o| shown(o) && modal(o) && belongs(o, w))
            .unwrap_or(w)
            .clone()
    }
    /// Raises the whole group with `w` above its siblings and below its own dialogs.
    pub fn raise(&mut self, w: &Window) {
        let (own, others): (Vec<_>, Vec<_>) = self
            .group(w)
            .into_iter()
            .filter(|o| o != w)
            .partition(|o| belongs(o, w));
        for o in &others {
            self.space.raise_element(o, false);
        }
        self.space.raise_element(w, true);
        for o in &own {
            self.space.raise_element(o, false);
        }
    }
    /// Centers a dialog over its parent when it first shows content.
    pub fn place(&mut self, w: &Window, rooms: &[outputs::Rect]) {
        let Some(owner) = ancestors(w).find_map(|s| {
            let mut all = self.space.elements();
            all.find(|o| shown(o) && top(o).wl_surface() == &s).cloned()
        }) else {
            return;
        };
        let (Some(at), size, own) = (
            self.space.element_location(&owner),
            owner.geometry().size,
            w.geometry().size,
        ) else {
            return;
        };
        let mut room = rooms[heads::holding(rooms, outputs::Rect::new(at, size))];
        if app_id(w) == "org.luma.PDF" {
            room.size.h -= surfaces::PRINT_BOTTOM;
        }
        self.space
            .map_element(w.clone(), centered(at, size, own, room), false);
        self.active = Some(w.clone());
    }
}
/// Keeps the title bar reachable when the dialog is larger than the room available.
fn centered(
    at: Pt,
    size: smithay::utils::Size<i32, Logical>,
    own: smithay::utils::Size<i32, Logical>,
    room: outputs::Rect,
) -> Pt {
    let x = at.x + (size.w - own.w) / 2;
    let y = at.y + (size.h - own.h) / 2;
    let end = room.loc + room.size;
    (
        x.min(end.x - own.w).max(room.loc.x),
        y.min(end.y - own.h).max(room.loc.y + surfaces::BAR),
    )
        .into()
}
impl App {
    /// A dialog joins the desktop where its parent is, even if it is not in view.
    pub(super) fn adopt(&mut self, s: &ToplevelSurface) {
        let Some(w) = self.find(s.wl_surface()) else {
            return;
        };
        if self.current.owner(&w) == w && self.desktops.adopt(&w) {
            self.current.space.unmap_elem(&w);
            self.focus(self.front());
        } else if shown(&w) {
            self.focus(self.front());
        }
    }
}
impl XdgDialogHandler for App {
    fn modal_changed(&mut self, s: ToplevelSurface, modal: bool) {
        if modal && self.find(s.wl_surface()).is_some_and(|w| shown(&w)) {
            self.focus(self.front());
        }
    }
}
smithay::delegate_xdg_dialog!(App);

#[test]
fn dialogs_center_and_stay_reachable() {
    let room = outputs::Rect::from_size((1000, 800).into());
    let place = |at: (i32, i32), size: (i32, i32), own: (i32, i32)| {
        let p = centered(at.into(), size.into(), own.into(), room);
        (p.x, p.y)
    };
    assert_eq!(place((100, 100), (600, 400), (200, 100)), (300, 250));
    assert_eq!(place((-300, 700), (400, 300), (300, 200)), (0, 600));
    assert_eq!(place((0, surfaces::BAR), (200, 100), (1200, 900)), (0, surfaces::BAR));
}
