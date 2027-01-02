//! Pointer gestures are local to the Wayland button grab. Persist only on release.
use super::*;

pub(super) struct Drag {
    id: String,
    pub source: usize,
    pub target: usize,
    start: Point<Pixels>,
    pub at: Point<Pixels>,
    pub moving: bool,
    pub remove: bool,
    pub(super) revision: u64,
    pinned: bool,
    launcher: bool,
}
fn distance(pos: [f32; 2], bounds: [f32; 4]) -> f32 {
    let [x, y] = pos;
    let [l, t, r, b] = bounds;
    (l - x).max(x - r).max(t - y).max(y - b).max(0.)
}
fn gap(axis: f32, pitch: f32, count: usize) -> usize {
    ((axis - END_INSET as f32) / pitch)
        .floor()
        .clamp(0., (count - 1) as f32) as usize
}
impl Drag {
    pub fn begin(i: usize, at: Point<Pixels>, desk: &Desk) -> Option<Self> {
        let item = desk.running.items.get(i)?;
        if !item.can_pin() && item.code != 'L' {
            return None;
        }
        Some(Self {
            id: item.id.clone(),
            source: i,
            target: i,
            start: at,
            at,
            moving: false,
            remove: false,
            revision: desk.running.revision,
            pinned: item.pinned,
            launcher: item.code == 'L',
        })
    }
    pub fn update(
        &mut self,
        at: Point<Pixels>,
        layout: (settings::Edge, bool, i32, usize, Splits),
    ) {
        let (edge, auto, n, count, splits) = layout;
        let x = f32::from(at.x);
        let y = f32::from(at.y);
        if !self.moving && (x - f32::from(self.start.x)).hypot(y - f32::from(self.start.y)) < 5. {
            return;
        }
        self.moving = true;
        self.at = at;
        let (w, h) = Dock::dimensions(edge, n, count, splits);
        let (l, t, sw, sh) = shelf(Dock::anchor(edge, auto).0, w, h).unwrap();
        let away = distance(
            [x, y],
            [l as f32, t as f32, (l + sw) as f32, (t + sh) as f32],
        );
        // Hysteresis keeps the remove indicator stable near the return threshold.
        self.remove = !self.launcher && self.pinned && away > if self.remove { 30. } else { 44. };
        self.target = if away > 44. || self.remove {
            self.source
        } else {
            gap(
                if edge == settings::Edge::Bottom {
                    x - l as f32
                } else {
                    y - t as f32
                },
                pitch(n) as f32,
                // Nothing moves past the fixed end of the Dock.
                splits[1].unwrap_or(count),
            )
        };
    }
    pub fn offset(&self, i: usize) -> f32 {
        if i > self.source && i <= self.target {
            -1.
        } else if i < self.source && i >= self.target {
            1.
        } else {
            0.
        }
    }
}

impl Dock {
    pub(super) fn capture(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let dock = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                let movement = dock.clone();
                w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if !phase.capture() {
                        return;
                    }
                    let _ = movement.update(cx, |d, cx| {
                        if let Some(drag) = &mut d.drag {
                            if e.pressed_button != Some(MouseButton::Left) {
                                d.drag = None;
                                d.skip_click = true;
                            } else {
                                drag.update(e.position, d.layout);
                                if drag.moving {
                                    d.hover = None;
                                    d.pointer = None
                                }
                            }
                            cx.notify();
                        }
                    });
                });
                w.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                    if e.button != MouseButton::Left || !phase.capture() {
                        return;
                    }
                    let _ = dock.update(cx, |d, cx| {
                        let Some(mut drag) = d.drag.take() else {
                            return;
                        };
                        drag.update(e.position, d.layout);
                        d.skip_click = drag.moving;
                        cx.notify();
                        if !drag.moving
                            || (!drag.remove && drag.source == drag.target)
                            || d.desk.read(cx).running.revision != drag.revision
                        {
                            return;
                        }
                        d.change(&drag.id, (!drag.remove).then_some(drag.target), cx);
                    });
                });
            },
        )
        .absolute()
        .size_full()
    }
    pub(super) fn change(&mut self, id: &str, slot: Option<usize>, cx: &mut Context<Self>) {
        self.context = None;
        self.shifts.fill(0.);
        self.desk
            .update(cx, |d, cx| match d.running.change(id, slot, cx) {
                Ok(true) if slot.is_none() => super::feedback::removed(cx),
                Err(err) => eprintln!("Luma Dock: {err}"),
                _ => {}
            });
        cx.notify()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn boundaries() {
        let rect = [116., 106., 350., 155.];
        assert_eq!(distance([140., 107.], rect), 0.);
        assert_eq!(distance([250., 55.], rect), 51.);
        assert_eq!(distance([43., 128.], rect), 73.);
        assert_eq!(distance([402., 128.], rect), 52.);
        assert_eq!(gap(-100., 37., 6), 0);
        assert_eq!(gap(73., 37., 6), 1);
        assert_eq!(gap(900., 37., 6), 5);
        assert_eq!(gap(23., 37., 1), 0);
    }
}
