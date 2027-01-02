//! Interactive xdg-shell resizing in logical coordinates.
use super::*;
use smithay::{input::pointer::CursorIcon, utils::Size, wayland::shell::xdg::SurfaceCachedState};

type Dimensions = Size<i32, Logical>;
const TOP: u32 = 1;
const BOTTOM: u32 = 2;
const LEFT: u32 = 4;
const RIGHT: u32 = 8;

fn edges(p: Pt, size: Dimensions) -> u32 {
    let (x, y) = (p.x, p.y);
    let (r, b) = (size.w - x, size.h - y);
    if x.min(y).min(r).min(b) < -5 || x.min(y).min(r).min(b) > 5 {
        return 0;
    }
    let h = if x <= 14 {
        LEFT
    } else if r <= 14 {
        RIGHT
    } else {
        0
    };
    let v = if y <= 14 {
        TOP
    } else if b <= 14 {
        BOTTOM
    } else {
        0
    };
    h | v
}

fn dimension(start: i32, delta: i32, min: i32, max: i32) -> i32 {
    let min = min.max(1);
    (start + delta).clamp(min, if max > 0 { max.max(min) } else { i32::MAX })
}

pub(super) struct Resize {
    pub window: Window,
    origin: Pt,
    start: Pt,
    size: Dimensions,
    min: Dimensions,
    max: Dimensions,
    edge: u32,
    last: Dimensions,
    end: Option<Serial>,
}

impl App {
    pub(super) fn drag_start(
        &self,
        s: &ToplevelSurface,
        seat: &wl_seat::WlSeat,
        serial: Serial,
    ) -> Option<(Window, Pt)> {
        let ptr = self.seat.get_pointer()?;
        if !self.seat.owns(seat)
            || self.current.full.is_some()
            || !ptr.has_grab(serial)
            || self.desktops.grab.is_some()
            || self.buttons & 1 == 0
            || self.drag.is_some()
            || self.resizing()
        {
            return None;
        }
        let start = ptr.grab_start_data()?;
        let (mut origin, _) = start.focus?;
        while let Some(parent) = smithay::wayland::compositor::get_parent(&origin) {
            origin = parent;
        }
        if start.button != 272 || origin != *s.wl_surface() {
            return None;
        }
        Some((self.find(&origin)?, start.location.to_i32_round()))
    }
    pub(super) fn resizing(&self) -> bool {
        self.resize.as_ref().is_some_and(|r| r.end.is_none())
    }

    pub(super) fn resize_cursor(&self) -> Option<CursorIcon> {
        match self.resize_edge {
            1 | 2 => Some(CursorIcon::NsResize),
            4 | 8 => Some(CursorIcon::EwResize),
            5 | 10 => Some(CursorIcon::NwseResize),
            6 | 9 => Some(CursorIcon::NeswResize),
            _ => None,
        }
    }
    pub(super) fn border(&self, w: &Window, target: Option<&WlSurface>) -> u32 {
        if self.current.full.is_some()
            || self.desktops.grab.is_some()
            || self.drag.is_some()
            || target.is_some_and(|s| s != top(w).wl_surface())
        {
            return 0;
        }
        let Some(loc) = self.current.space.element_location(w) else {
            return 0;
        };
        let e = edges(self.pointer.to_i32_round() - loc, w.geometry().size);
        if e == 0 {
            return 0;
        }
        Self::allowed(w, e)
    }
    fn allowed(w: &Window, e: u32) -> u32 {
        if matches!(
            app_id(w).as_str(),
            "org.luma.PDF" | "org.luma.About" | "org.luma.Alert" | "org.luma.Applications" | "org.luma.Calculator"
        ) {
            return 0;
        }
        let (min, max) = limits(w);
        let mut edge = e;
        if min.w > 0 && min.w == max.w {
            edge &= !(LEFT | RIGHT)
        }
        if min.h > 0 && min.h == max.h {
            edge &= !(TOP | BOTTOM)
        }
        edge
    }
    pub(super) fn begin_resize(&mut self, w: Window, start: Pt, edge: u32) -> bool {
        let edge = Self::allowed(&w, edge);
        let Some(origin) = self.current.space.element_location(&w) else {
            return false;
        };
        if edge == 0 || !shown(&w) {
            return false;
        }
        let size = w.geometry().size;
        let (mut min, mut max) = limits(&w);
        if edge & TOP != 0 {
            let room = self.room(&w);
            let bar = if room.loc == (0, 0).into() {
                surfaces::BAR
            } else {
                room.loc.y
            };
            let available = size.h + (origin.y - bar).max(0);
            if max.h == 0 || max.h > available {
                max.h = available;
            }
        }
        let (width, height) = match app_id(&w).as_str() {
            "org.luma.Settings" => (720, 420),
            "org.luma.Notes" | "org.luma.Finder" => (580, 300),
            _ => (100, 64),
        };
        min.w = min.w.max(width.min(size.w));
        min.h = min.h.max(height.min(size.h));
        self.resize_edge = edge;
        self.resize = Some(Resize {
            window: w,
            origin,
            start,
            size,
            min,
            max,
            edge,
            last: size,
            end: None,
        });
        self.update_resize(false);
        true
    }
    pub(super) fn update_resize(&mut self, finish: bool) {
        let Some(r) = self.resize.as_mut().filter(|r| r.end.is_none()) else {
            return;
        };
        let d = self.pointer.to_i32_round() - r.start;
        let dx = if r.edge & LEFT != 0 {
            -d.x
        } else if r.edge & RIGHT != 0 {
            d.x
        } else {
            0
        };
        let dy = if r.edge & TOP != 0 {
            -d.y
        } else if r.edge & BOTTOM != 0 {
            d.y
        } else {
            0
        };
        let size = (
            dimension(r.size.w, dx, r.min.w, r.max.w),
            dimension(r.size.h, dy, r.min.h, r.max.h),
        )
            .into();
        if r.last == size && !finish {
            return;
        }
        let surface = top(&r.window);
        surface.with_pending_state(|s| {
            s.size = Some(size);
            if finish {
                s.states.unset(xdg_toplevel::State::Resizing);
            } else {
                s.states.set(xdg_toplevel::State::Resizing);
            }
        });
        r.last = size;
        if finish {
            r.end = Some(surface.send_configure());
            self.resize_edge = 0;
        } else {
            surface.send_pending_configure();
        }
    }
    pub(super) fn abort_resize(&mut self) {
        if let Some(r) = self.resize.as_mut() {
            let surface = top(&r.window);
            surface.with_pending_state(|s| {
                s.size = Some(r.size);
                s.states.unset(xdg_toplevel::State::Resizing);
            });
            r.end = Some(surface.send_configure());
            self.resize_edge = 0;
        }
    }
    pub(super) fn cancel_resize(&mut self) {
        self.update_resize(true);
        self.resize = None;
        self.resize_edge = 0;
    }
    // A terminal may round to character cells. Anchor the opposite edge using
    // the committed geometry, even when the last buffer arrives after release.
    pub(super) fn resize_commit(&mut self, w: &Window) {
        let Some(r) = self.resize.as_ref().filter(|r| &r.window == w) else {
            return;
        };
        let size = w.geometry().size;
        let mut loc = r.origin;
        if r.edge & LEFT != 0 {
            loc.x += r.size.w - size.w;
        }
        if r.edge & TOP != 0 {
            loc.y += r.size.h - size.h;
        }
        if loc != self.current.space.element_location(w).unwrap_or(loc) {
            self.current.space.map_element(w.clone(), loc, false);
        }
        if let Some(end) = r.end {
            let serial = with_states(top(w).wl_surface(), |s| {
                s.data_map
                    .get::<XdgToplevelSurfaceData>()?
                    .lock()
                    .ok()?
                    .current_serial
            });
            if serial.is_some_and(|v| v >= end) {
                self.resize = None;
            }
        }
    }
}
fn limits(w: &Window) -> (Dimensions, Dimensions) {
    with_states(top(w).wl_surface(), |s| {
        let mut data = s.cached_state.get::<SurfaceCachedState>();
        let state = data.current();
        (state.min_size, state.max_size)
    })
}
#[test]
fn borders_leave_the_content_alone() {
    for (x, y, e) in [
        (0, 0, 5),
        (198, 9, 9),
        (5, 199, 6),
        (199, 197, 10),
        (80, 0, 1),
        (80, 198, 2),
        (1, 40, 4),
        (199, 40, 8),
        (7, 7, 0),
        (80, 70, 0),
        (-9, 90, 0),
    ] {
        assert_eq!(edges((x, y).into(), (200, 200).into()), e);
    }
    assert_eq!(dimension(200, -180, 120, 0), 120);
    assert_eq!(dimension(200, 180, 120, 260), 260);
}
