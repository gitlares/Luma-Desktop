//! The desktop across several displays. The main one keeps the menu bar, the Dock and the
//! origin, so most of Luma only needs to know about that one.
use super::*;
use outputs::{Look, Rect, Role};
type Area = smithay::utils::Size<i32, Logical>;

/// A display in use, other than the main one and its mirrors.
pub(super) struct Head {
    name: String,
    output: Output,
    global: smithay::reexports::wayland_server::backend::GlobalId,
    scale: f64,
}
/// Everything drawing needs to know about one display.
#[derive(Clone)]
pub(super) struct View {
    pub name: String,
    pub output: Output,
    pub scale: f64,
    pub rect: Rect,
}
fn area(output: &Output, scale: f64) -> Area {
    let mode = output.current_mode().unwrap();
    mode.size.to_f64().to_logical(scale).to_i32_round()
}
/// The display that shows most of a window, or else the main one.
pub(super) fn holding(rects: &[Rect], window: Rect) -> usize {
    let shared = |r: &Rect| {
        let common = r.intersection(window).map(|i| i.size);
        common.map_or(0, |s| i64::from(s.w) * i64::from(s.h))
    };
    let mut best = (0, 0);
    for (i, r) in rects.iter().enumerate() {
        if shared(r) > best.1 {
            best = (i, shared(r));
        }
    }
    best.0
}
/// Brings back what would end up outside. Windows that still fit stay where they are.
fn reachable(at: Pt, size: Area, room: Rect) -> Pt {
    let side = |at: i32, size: i32, start: i32, end: i32| {
        if at + size > end || at + size <= start {
            (end - size).max(start)
        } else {
            at
        }
    };
    let top = room.loc.y + surfaces::BAR;
    (
        side(at.x, size.w, room.loc.x, room.loc.x + room.size.w),
        side(at.y, size.h, top, room.loc.y + room.size.h).max(top),
    )
        .into()
}
/// Keeps the pointer on a display. At an edge without a neighbor it slides along.
pub(super) fn confine(p: Point<f64, Logical>, rects: &[Rect]) -> Point<f64, Logical> {
    if rects.iter().any(|r| r.to_f64().contains(p)) {
        return p;
    }
    let inside = |r: &Rect| {
        let r = r.to_f64();
        let x = p.x.clamp(r.loc.x, r.loc.x + r.size.w - 1.);
        let y = p.y.clamp(r.loc.y, r.loc.y + r.size.h - 1.);
        let far = (p.x - x).powi(2) + (p.y - y).powi(2);
        (far, Point::from((x, y)))
    };
    rects
        .iter()
        .map(inside)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(p, |(_, p)| p)
}
/// The scale last sent to a window.
struct Sent(std::cell::Cell<f64>);

fn send_scale(root: &WlSurface, scale: f64) {
    use smithay::wayland::compositor::{TraversalAction, with_surface_tree_downward};
    with_surface_tree_downward(
        root,
        (),
        |_, _, _| TraversalAction::DoChildren(()),
        |_, states, _| with_fractional_scale(states, |f| f.set_preferred_scale(scale)),
        |_, _, _| true,
    );
}
impl Workspace {
    fn rect(&self, w: &Window) -> Option<Rect> {
        let at = self.space.element_location(w)?;
        Some(Rect::new(at, w.geometry().size))
    }
    /// Windows stay on their display wherever it is now, or go to the main one without it.
    fn follow(&mut self, old: &[(String, Rect)], new: &[(String, Rect)]) {
        let rects: Vec<_> = old.iter().map(|o| o.1).collect();
        let moved = |at: Pt, size: Area| {
            let (name, from) = &old[holding(&rects, Rect::new(at, size))];
            let to = new.iter().find(|n| n.0 == *name).unwrap_or(&new[0]).1;
            let size: Area = (
                size.w.min(to.size.w),
                size.h.min(to.size.h - surfaces::BAR),
            )
                .into();
            (reachable(at - from.loc + to.loc, size, to), size, to)
        };
        let full = self.full.as_ref().map(|f| f.0.clone());
        // Mapping again puts a window on top, so go through all of them from the bottom.
        let windows: Vec<_> = self.space.elements().cloned().collect();
        for w in windows {
            let rect = self.rect(&w).unwrap();
            let (mut at, size, room) = moved(rect.loc, rect.size);
            if Some(&w) == full.as_ref() {
                at = room.loc;
                top(&w).with_pending_state(|s| s.size = Some(room.size));
            } else if size != rect.size {
                top(&w).with_pending_state(|s| s.size = Some(size));
            }
            if top(&w).is_initial_configure_sent() {
                top(&w).send_pending_configure();
            }
            self.space.map_element(w, at, false);
        }
        for (w, at) in &mut self.hidden {
            *at = moved(*at, w.geometry().size).0;
        }
        if let Some((_, at, size)) = &mut self.full {
            (*at, *size, _) = moved(*at, *size);
        }
    }
    fn outputs(&mut self, app: &[View]) {
        let old: Vec<_> = self.space.outputs().cloned().collect();
        for o in old {
            if !app.iter().any(|v| v.output == o) {
                self.space.unmap_output(&o);
            }
        }
        for v in app {
            self.space.map_output(&v.output, v.rect.loc);
        }
    }
}
impl App {
    /// The main display first. Mirrors show the same view and do not count.
    pub(super) fn views(&self) -> Vec<View> {
        let main = View {
            name: self.main.clone(),
            output: self.output.clone(),
            scale: self.scale,
            rect: Rect::from_size(self.extent()),
        };
        let others = self.heads.iter().map(|h| View {
            name: h.name.clone(),
            output: h.output.clone(),
            scale: h.scale,
            rect: Rect::new(h.output.current_location(), area(&h.output, h.scale)),
        });
        std::iter::once(main).chain(others).collect()
    }
    pub(super) fn rects(&self) -> Vec<Rect> {
        self.views().into_iter().map(|v| v.rect).collect()
    }
    /// The area of the display that holds a window.
    pub(super) fn room(&self, w: &Window) -> Rect {
        let rects = self.rects();
        let window = self.current.rect(w);
        rects[window.map_or(0, |r| holding(&rects, r))]
    }
    pub(super) fn under_pointer(&self) -> Rect {
        let rects = self.rects();
        let inside = rects.iter().find(|r| r.to_f64().contains(self.pointer));
        *inside.unwrap_or(&rects[0])
    }
    /// The full screen window, when it covers this area.
    pub(super) fn full_in(&self, area: Rect) -> Option<&Window> {
        let (w, _, _) = self.current.full.as_ref()?;
        (self.room(w) == area).then_some(w)
    }
    /// Moves every workspace to the outputs on show. Inactive ones have none.
    pub(super) fn show_outputs(&mut self) {
        let views = self.views();
        self.current.outputs(&views);
    }
    pub(super) fn hide_outputs(&mut self) {
        self.current.outputs(&[]);
    }
    /// Windows are drawn by their applications at the scale of the display they are on.
    pub(super) fn send_scales(&self) {
        let views = self.views();
        let rects: Vec<_> = views.iter().map(|v| v.rect).collect();
        for w in self.current.space.elements() {
            let Some(rect) = self.current.rect(w) else {
                continue;
            };
            let view = &views[holding(&rects, rect)];
            w.user_data()
                .insert_if_missing(|| Sent(std::cell::Cell::new(0.)));
            let sent = w.user_data().get::<Sent>().unwrap();
            if sent.0.replace(view.scale) != view.scale {
                send_scale(top(w).wl_surface(), view.scale);
            }
        }
    }
    /// Tell what was drawn on a display to go on. Each window follows the display that holds it.
    pub(super) fn frames_done(&self, index: usize, time: Duration) {
        let views = self.views();
        let rects: Vec<_> = views.iter().map(|v| v.rect).collect();
        let output = &views[index].output;
        for w in self.current.space.elements() {
            let held = self.current.rect(w).map_or(0, |r| holding(&rects, r));
            if held == index {
                w.send_frame(output, time, None, |_, _| Some(output.clone()))
            }
        }
        if index == 0 {
            self.send_cursor_frame(time);
            for layer in layer_map_for_output(output).layers() {
                layer.send_frame(output, time, None, |_, _| Some(output.clone()))
            }
        }
    }
    /// The first scale for a surface. A later one follows when its window changes display.
    pub(super) fn scale_for(&self, s: &WlSurface) -> f64 {
        let mut root = s.clone();
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
            root = parent;
        }
        if let Some(popup) = self.popups.find_popup(&root)
            && let Ok(owner) = smithay::desktop::find_popup_root_surface(&popup)
        {
            root = owner;
        }
        let sent = self.find(&root).and_then(|w| {
            let scale = w.user_data().get::<Sent>()?.0.get();
            (scale > 0.).then_some(scale)
        });
        sent.unwrap_or(self.scale)
    }
    /// Displays came, went, moved or changed mode. Nothing restarts. The main one comes first.
    pub(super) fn arrange(&mut self, looks: &[Look]) {
        let old: Vec<_> = self.views().into_iter().map(|v| (v.name, v.rect)).collect();
        self.dismiss_popups();
        self.cancel_cycle();
        self.drag = None;
        for g in self.leaving.drain(..) {
            self.dh.remove_global::<App>(g);
        }
        let set = |output: &Output, look: &Look| {
            let before = output.current_mode();
            output.change_current_state(
                Some(look.mode),
                Some(Transform::Normal),
                Some(Scale::Fractional(look.scale)),
                Some(look.at.into()),
            );
            output.set_preferred(look.mode);
            if let Some(m) = before.filter(|m| *m != look.mode) {
                output.delete_mode(m);
            }
        };
        set(&self.output, &looks[0]);
        self.main = looks[0].name.clone();
        self.scale = looks[0].scale;
        let mut heads = std::mem::take(&mut self.heads);
        for look in looks.iter().filter(|l| l.role == Role::Extended) {
            let head = match heads.iter().position(|h| h.name == look.name) {
                Some(i) => {
                    let mut head = heads.remove(i);
                    set(&head.output, look);
                    head.scale = look.scale;
                    head
                }
                None => {
                    let output = Output::new(
                        format!("Luma-{}", look.name),
                        PhysicalProperties {
                            size: look.mm.into(),
                            subpixel: Subpixel::Unknown,
                            make: "Luma".into(),
                            model: "Monitor".into(),
                        },
                    );
                    set(&output, look);
                    Head {
                        name: look.name.clone(),
                        global: output.create_global::<App>(&self.dh),
                        output,
                        scale: look.scale,
                    }
                }
            };
            self.heads.push(head);
        }
        // Applications may still be binding a display that just left. Remove it next time.
        for h in heads {
            self.dh.disable_global::<App>(h.global.clone());
            self.leaving.push(h.global);
        }
        let new: Vec<_> = self.views().into_iter().map(|v| (v.name, v.rect)).collect();
        self.show_outputs();
        self.current.follow(&old, &new);
        self.desktops.each(|ws| ws.follow(&old, &new));
        let mut layers = layer_map_for_output(&self.output);
        layers.arrange();
        for l in layers.layers() {
            l.layer_surface().send_pending_configure();
            send_scale(l.wl_surface(), self.scale);
        }
        drop(layers);
        self.current.space.refresh();
        self.send_scales();
        // The pointer stays at the same place of its display too.
        let at = old
            .iter()
            .find(|o| o.1.to_f64().contains(self.pointer))
            .unwrap_or(&old[0]);
        let to = new.iter().find(|n| n.0 == at.0).unwrap_or(&new[0]).1;
        self.pointer += (to.loc - at.1.loc).to_f64();
        let rects: Vec<_> = new.iter().map(|n| n.1).collect();
        self.pointer = confine(self.pointer, &rects);
        self.refresh_pointer();
        self.publish();
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rects() -> Vec<Rect> {
        vec![
            Rect::new((0, 0).into(), (1920, 1080).into()),
            Rect::new((-1280, 100).into(), (1280, 800).into()),
        ]
    }
    #[test]
    fn a_window_belongs_to_the_display_that_shows_most_of_it() {
        let at = |x: i32| holding(&rects(), Rect::new((x, 200).into(), (600, 400).into()));
        assert_eq!([at(100), at(-200), at(-400), at(9000)], [0, 0, 1, 0]);
    }
    #[test]
    fn windows_come_back_into_view() {
        let place = |at: (i32, i32), size: (i32, i32)| {
            let p = reachable(at.into(), size.into(), rects()[1]);
            (p.x, p.y)
        };
        assert_eq!(place((-1300, 200), (600, 400)), (-1300, 200));
        assert_eq!(place((300, 2000), (600, 400)), (-600, 500));
        assert_eq!(place((-1000, 0), (600, 400)), (-1000, 132));
        assert_eq!(place((-1000, 110), (1280, 768)), (-1280, 132));
    }
    #[test]
    fn the_pointer_crosses_shared_edges_and_stops_at_the_others() {
        let go = |x: f64, y: f64| {
            let p = confine((x, y).into(), &rects());
            (p.x, p.y)
        };
        assert_eq!(go(-5., 300.), (-5., 300.));
        assert_eq!(go(-3., 50.), (0., 50.));
        assert_eq!(go(500., -20.), (500., 0.));
        assert_eq!(go(-700., 2000.), (-700., 899.));
        assert_eq!(go(3000., 3000.), (1919., 1079.));
    }
}
