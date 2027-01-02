//! Scrolling and trackpad gestures. Applications receive both as Wayland describes them.
//! Three or four fingers sideways move between desktops, which follow the fingers.
use super::*;
use smithay::{
    backend::input::{Axis, AxisRelativeDirection, AxisSource},
    input::pointer::{
        AxisFrame, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
        GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
        GestureSwipeEndEvent, GestureSwipeUpdateEvent,
    },
};

/// Finger travel, in libinput units, that crosses a whole desktop.
const SPAN: f64 = 400.;
/// Travel before deciding whether a swipe goes sideways.
const DECIDE: f64 = 10.;
const SETTLE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug)]
pub(super) struct Scroll {
    pub source: AxisSource,
    /// Horizontal and vertical.
    pub amount: (f64, f64),
    /// Wheels only, in 120ths of a notch.
    pub v120: Option<(i32, i32)>,
    /// The fingers left this axis. Applications use it to start their own inertia.
    pub stop: (bool, bool),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Gesture {
    SwipeBegin(u32),
    SwipeUpdate(f64, f64),
    SwipeEnd(bool),
    PinchBegin(u32),
    PinchUpdate { delta: (f64, f64), scale: f64, rotation: f64 },
    PinchEnd(bool),
    HoldBegin(u32),
    HoldEnd(bool),
}

/// A swipe that the compositor keeps for itself.
struct Claim {
    travel: (f64, f64),
    sideways: Option<bool>,
    /// Where the desktop was when the fingers came down.
    start: f64,
    time: u32,
}

#[derive(Default)]
pub(super) struct Slide {
    claim: Option<Claim>,
    /// Displacement of the current desktop, in desktop widths. Negative to the left.
    pub offset: f64,
    /// In widths per second.
    velocity: f64,
    settle: Option<(f64, Instant)>,
    reduce_motion: bool,
}
impl Slide {
    pub fn moving(&self) -> bool {
        self.settle.is_some()
    }
}

/// Where the fingers put the desktop. Beyond the first and last one it resists.
fn resist(offset: f64, left: bool, right: bool) -> f64 {
    let open = if offset > 0. { left } else { right };
    let offset = offset.clamp(-1., 1.);
    if open { offset } else { offset * 0.2 }
}
/// Desktops to move when the fingers lift. A flick counts as the distance it would cover.
fn release(offset: f64, velocity: f64) -> isize {
    let reach = offset + velocity * 0.15;
    // A flick against the movement cancels, and never jumps to the other side.
    if reach <= -0.5 && offset < 0. {
        1
    } else if reach >= 0.5 && offset > 0. {
        -1
    } else {
        0
    }
}
/// Left of the way at time `t` from 0 to 1, slowing down at the end.
fn ease(t: f64) -> f64 {
    (1. - t.clamp(0., 1.)).powi(3)
}
fn reduce_motion() -> bool {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let text = config.and_then(|c| std::fs::read_to_string(c.join("luma/settings.toml")).ok());
    text.is_some_and(|t| t.lines().any(|l| l.replace(' ', "") == "reduce_motion=true"))
}

impl App {
    /// Applications get axis and gesture events only where the pointer is now.
    fn aim(&mut self, time: u32) {
        let (target, window) = self.hit();
        if let Some(w) = &window {
            self.expect_reply(w);
        }
        let pointer = self.seat.get_pointer().unwrap();
        if target.as_ref().map(|t| &t.0) != pointer.current_focus().as_ref() {
            let motion = smithay::input::pointer::MotionEvent {
                location: self.pointer,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            };
            pointer.motion(self, target, &motion);
        }
    }
    /// A scroll from a device, with the speed chosen for it. libinput already inverted it.
    pub(super) fn scroll(&mut self, mut scroll: Scroll, time: u32) {
        let finger = scroll.source == AxisSource::Finger;
        let factor = self.pointing.config.scroll_factor(finger);
        scroll.amount = (scroll.amount.0 * factor, scroll.amount.1 * factor);
        scroll.v120 = scroll.v120.map(|(x, y)| {
            let scaled = |v: i32, rest: &mut f64| {
                let total = f64::from(v) * factor + *rest;
                *rest = total.fract();
                total.trunc() as i32
            };
            (
                scaled(x, &mut self.wheel_rest.0),
                scaled(y, &mut self.wheel_rest.1),
            )
        });
        self.send_scroll(scroll, self.pointing.config.natural, time);
    }
    pub(super) fn send_scroll(&mut self, scroll: Scroll, inverted: bool, time: u32) {
        if self.move_button || self.drag.is_some() || self.resizing() {
            return;
        }
        self.aim(time);
        let mut frame = AxisFrame::new(time).source(scroll.source);
        let v120 = scroll.v120.unwrap_or_default();
        for (axis, amount, steps, stop) in [
            (Axis::Horizontal, scroll.amount.0, v120.0, scroll.stop.0),
            (Axis::Vertical, scroll.amount.1, v120.1, scroll.stop.1),
        ] {
            if inverted {
                frame = frame.relative_direction(axis, AxisRelativeDirection::Inverted);
            }
            if amount != 0. {
                frame = frame.value(axis, amount);
            }
            if steps != 0 {
                frame = frame.v120(axis, steps);
            }
            if stop {
                frame = frame.stop(axis);
            }
        }
        let pointer = self.seat.get_pointer().unwrap();
        pointer.axis(self, frame);
        pointer.frame(self);
    }
    pub(super) fn gesture(&mut self, gesture: Gesture, time: u32) {
        let pointer = self.seat.get_pointer().unwrap();
        let serial = || SERIAL_COUNTER.next_serial();
        match gesture {
            Gesture::SwipeBegin(fingers) => {
                if fingers == u32::from(self.pointing.config.swipe) {
                    self.slide.claim = Some(Claim {
                        travel: (0., 0.),
                        sideways: None,
                        start: self.slide.offset,
                        time,
                    });
                    self.slide.settle = None;
                    self.slide.velocity = 0.;
                    self.slide.reduce_motion = reduce_motion();
                } else {
                    self.aim(time);
                    self.swiping = true;
                    let event = GestureSwipeBeginEvent {
                        serial: serial(),
                        time,
                        fingers,
                    };
                    pointer.gesture_swipe_begin(self, &event);
                }
            }
            Gesture::SwipeUpdate(dx, dy) => {
                if self.slide.claim.is_some() {
                    self.follow_swipe(dx, dy, time);
                } else if self.swiping {
                    let delta = (dx, dy).into();
                    pointer.gesture_swipe_update(self, &GestureSwipeUpdateEvent { time, delta });
                }
            }
            Gesture::SwipeEnd(cancelled) => {
                if self.slide.claim.is_some() {
                    self.finish_swipe(cancelled);
                } else if std::mem::take(&mut self.swiping) {
                    let event = GestureSwipeEndEvent {
                        serial: serial(),
                        time,
                        cancelled,
                    };
                    pointer.gesture_swipe_end(self, &event);
                }
            }
            Gesture::PinchBegin(fingers) => {
                self.aim(time);
                self.pinching = true;
                let event = GesturePinchBeginEvent {
                    serial: serial(),
                    time,
                    fingers,
                };
                pointer.gesture_pinch_begin(self, &event);
            }
            Gesture::PinchUpdate {
                delta,
                scale,
                rotation,
            } => {
                if self.pinching {
                    let config = self.pointing.config;
                    let event = GesturePinchUpdateEvent {
                        time,
                        delta: delta.into(),
                        scale: if config.zoom { scale } else { 1. },
                        rotation: if config.rotate { rotation } else { 0. },
                    };
                    pointer.gesture_pinch_update(self, &event);
                }
            }
            Gesture::PinchEnd(cancelled) => {
                if std::mem::take(&mut self.pinching) {
                    let event = GesturePinchEndEvent {
                        serial: serial(),
                        time,
                        cancelled,
                    };
                    pointer.gesture_pinch_end(self, &event);
                }
            }
            Gesture::HoldBegin(fingers) => {
                self.aim(time);
                self.holding = true;
                let event = GestureHoldBeginEvent {
                    serial: serial(),
                    time,
                    fingers,
                };
                pointer.gesture_hold_begin(self, &event);
            }
            Gesture::HoldEnd(cancelled) => {
                if std::mem::take(&mut self.holding) {
                    let event = GestureHoldEndEvent {
                        serial: serial(),
                        time,
                        cancelled,
                    };
                    pointer.gesture_hold_end(self, &event);
                }
            }
        }
    }
    fn follow_swipe(&mut self, dx: f64, dy: f64, time: u32) {
        let sides = (
            self.desktops.beside(-1).is_some(),
            self.desktops.beside(1).is_some(),
        );
        let free = self.can_switch();
        let Some(claim) = self.slide.claim.as_mut() else {
            return;
        };
        claim.travel = (claim.travel.0 + dx, claim.travel.1 + dy);
        let (x, y) = claim.travel;
        if claim.sideways.is_none() && x.hypot(y) >= DECIDE {
            claim.sideways = Some(x.abs() > y.abs() && free);
        }
        if claim.sideways != Some(true) {
            return;
        }
        let offset = resist(claim.start + x / SPAN, sides.0, sides.1);
        let seconds = f64::from(time.saturating_sub(claim.time).max(1)) / 1000.;
        claim.time = time;
        let now = (offset - self.slide.offset) / seconds;
        self.slide.velocity = self.slide.velocity * 0.4 + now * 0.6;
        self.slide.offset = offset;
        self.dirty = true;
    }
    fn finish_swipe(&mut self, cancelled: bool) {
        let Some(claim) = self.slide.claim.take() else {
            return;
        };
        let moved = claim.sideways == Some(true) && !cancelled;
        let delta = if moved {
            release(self.slide.offset, self.slide.velocity)
        } else {
            0
        };
        let mut left = self.slide.offset;
        if delta != 0 && self.desktops.beside(delta).is_some() && self.can_switch() {
            // The same action as Control and the arrows. The new desktop arrives from its side.
            self.adjacent(delta, false);
            left += delta as f64;
        }
        if self.slide.reduce_motion || left == 0. {
            self.slide.offset = 0.;
        } else {
            self.slide.offset = left;
            self.slide.settle = Some((left, Instant::now()));
        }
        self.dirty = true;
    }
    /// Moves a released desktop into place. Asks to draw only while it moves.
    pub(super) fn animate(&mut self) -> bool {
        let Some((from, since)) = self.slide.settle else {
            return false;
        };
        let t = since.elapsed().as_secs_f64() / SETTLE.as_secs_f64();
        self.slide.offset = from * ease(t);
        if t >= 1. {
            self.slide.settle = None;
            self.slide.offset = 0.;
        }
        true
    }
    /// Drops a slide in progress without moving to another desktop.
    pub(super) fn stop_slide(&mut self) {
        self.slide.claim = None;
        self.slide.settle = None;
        self.slide.offset = 0.;
        self.dirty = true;
    }
    /// The seat is going away. Applications must not wait for the fingers to lift.
    pub(super) fn cancel_gestures(&mut self, time: u32) {
        self.gesture(Gesture::SwipeEnd(true), time);
        self.gesture(Gesture::PinchEnd(true), time);
        self.gesture(Gesture::HoldEnd(true), time);
        self.stop_slide();
    }
    /// Virtual stand-ins for a trackpad and a wheel:
    /// `scroll finger|wheel|continuous X Y`, `scroll stop` and `gesture ...`.
    pub(super) fn pretend(&mut self, message: &str, time: u32) -> bool {
        let mut words = message.split_whitespace();
        let kind = words.next();
        let words: Vec<_> = words.collect();
        let number = |i: usize| words.get(i).and_then(|v| v.parse::<f64>().ok());
        let fingers = || number(2).map(|n| n as u32);
        let cancelled = || words.get(2) == Some(&"cancel");
        match (kind, words.first().copied(), words.get(1).copied()) {
            (Some("scroll"), Some("stop"), _) => self.scroll(
                Scroll {
                    source: AxisSource::Finger,
                    amount: (0., 0.),
                    v120: None,
                    stop: (true, true),
                },
                time,
            ),
            (Some("scroll"), Some(source), _) => {
                let source = match source {
                    "finger" => AxisSource::Finger,
                    "wheel" => AxisSource::Wheel,
                    "continuous" => AxisSource::Continuous,
                    _ => return true,
                };
                let (Some(x), Some(y)) = (number(1), number(2)) else {
                    return true;
                };
                // A wheel reports notches, of 15 units and 120 steps each.
                let wheel = source == AxisSource::Wheel;
                let amount = if wheel { (x * 15., y * 15.) } else { (x, y) };
                let v120 = wheel.then(|| ((x * 120.) as i32, (y * 120.) as i32));
                let stop = (false, false);
                self.scroll(Scroll { source, amount, v120, stop }, time);
            }
            (Some("gesture"), Some("swipe"), Some("begin")) => {
                if let Some(n) = fingers() {
                    self.gesture(Gesture::SwipeBegin(n), time);
                }
            }
            (Some("gesture"), Some("swipe"), Some("update")) => {
                if let (Some(x), Some(y)) = (number(2), number(3)) {
                    self.gesture(Gesture::SwipeUpdate(x, y), time);
                }
            }
            (Some("gesture"), Some("swipe"), Some("end")) => {
                self.gesture(Gesture::SwipeEnd(cancelled()), time)
            }
            (Some("gesture"), Some("pinch"), Some("begin")) => {
                if let Some(n) = fingers() {
                    self.gesture(Gesture::PinchBegin(n), time);
                }
            }
            (Some("gesture"), Some("pinch"), Some("update")) => {
                if let (Some(scale), Some(rotation)) = (number(2), number(3)) {
                    let delta = (0., 0.);
                    self.gesture(Gesture::PinchUpdate { delta, scale, rotation }, time);
                }
            }
            (Some("gesture"), Some("pinch"), Some("end")) => {
                self.gesture(Gesture::PinchEnd(cancelled()), time)
            }
            (Some("gesture"), Some("hold"), Some("begin")) => {
                if let Some(n) = fingers() {
                    self.gesture(Gesture::HoldBegin(n), time);
                }
            }
            (Some("gesture"), Some("hold"), Some("end")) => {
                self.gesture(Gesture::HoldEnd(cancelled()), time)
            }
            _ => return false,
        }
        true
    }
}

#[cfg(not(feature = "vulkan-lab"))]
impl App {
    /// The desktop that is sliding into view, if any.
    pub(super) fn incoming(&self) -> Option<&Workspace> {
        match self.slide.offset {
            o if o < 0. => self.desktops.beside(1),
            o if o > 0. => self.desktops.beside(-1),
            _ => None,
        }
    }
    /// What one display shows while two desktops slide past it. The menu bar and the Dock stay.
    pub(super) fn slide_scene(&mut self, view: &heads::View, scene: &mut Vec<Draw>) {
        use smithay::backend::renderer::element::AsRenderElements;
        let scale = view.scale.into();
        let offset = self.slide.offset;
        let shift = (offset * f64::from(view.rect.size.w)).round() as i32;
        let next = if offset < 0. {
            view.rect.size.w
        } else {
            -view.rect.size.w
        };
        let mut windows = Vec::new();
        for (space, dx) in std::iter::once((&self.current.space, shift))
            .chain(self.incoming().map(|ws| (&ws.space, shift + next)))
        {
            for w in space.elements().rev() {
                if let Some(at) = space.element_location(w) {
                    let at = at - w.geometry().loc - view.rect.loc + Point::from((dx, 0));
                    windows.push((w.clone(), at));
                }
            }
        }
        let map = layer_map_for_output(&view.output);
        let layers = |above: bool, renderer: &mut GlesRenderer, scene: &mut Vec<Draw>| {
            for l in map.layers().rev() {
                if matches!(l.layer(), Layer::Overlay | Layer::Top) != above {
                    continue;
                }
                let Some(at) = map.layer_geometry(l) else {
                    continue;
                };
                let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = l.render_elements(
                    renderer,
                    at.loc.to_physical_precise_round(view.scale),
                    scale,
                    1.,
                );
                scene.extend(elements.into_iter().map(Draw::from));
            }
        };
        let full = self.current.full.is_some();
        if !full {
            layers(true, &mut self.renderer, scene);
        }
        for (w, at) in windows {
            let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = w.render_elements(
                &mut self.renderer,
                at.to_physical_precise_round(view.scale),
                scale,
                1.,
            );
            scene.extend(elements.into_iter().map(Draw::from));
        }
        layers(false, &mut self.renderer, scene);
    }
}

#[test]
fn a_swipe_moves_past_half_way_or_with_a_flick() {
    assert_eq!(release(-0.6, 0.), 1);
    assert_eq!(release(0.6, 0.), -1);
    assert_eq!(release(-0.3, 0.), 0);
    assert_eq!(release(-0.2, -3.), 1);
    assert_eq!(release(0.2, 3.), -1);
    // Flicking back cancels.
    assert_eq!(release(-0.6, 2.), 0);
    assert_eq!(release(-0.1, 9.), 0);
}
#[test]
fn the_first_and_last_desktop_resist() {
    assert_eq!(resist(-0.5, true, true), -0.5);
    assert_eq!(resist(0.5, false, true), 0.1);
    assert_eq!(resist(-0.5, true, false), -0.1);
    assert_eq!(resist(-3., true, true), -1.);
    assert_eq!((ease(0.), ease(1.), ease(2.)), (1., 0., 0.));
}
