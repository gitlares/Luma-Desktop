//! Shared application artwork and the shell's event-driven Dock.
use super::*;
use dock_layout::*;
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Instant,
};

const GEAR:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linejoin="round"><path d="M10 2h4l.6 2.6 2 .9 2.3-1.3 2.6 3-1.5 2.1.7 2 2 1-.7 3.7-2.6.2-1.2 1.8.6 2.3-3.5 1.6-1.6-2h-3.4l-1.6 2-3.5-1.6.6-2.3-1.2-1.8L2 16l-.7-3.7 2-1 .7-2-1.5-2.1 2.6-3 2.3 1.3 2-.9z"/><circle cx="12" cy="12" r="4"/></svg>"#;
const TERM: &[u8] = include_bytes!("../../../assets/brand/terminal.svg");

pub fn label(code: char) -> &'static str {
    match code {
        'L' => &ui().applications,
        'F' => &ui().finder,
        'N' => &ui().notes,
        'C' => &ui().calculator,
        'T' => &ui().terminal,
        'S' => &ui().settings,
        _ => "App",
    }
}

fn icon_key(entry: &str) -> Option<&str> {
    let mut main = false;
    for line in entry.lines().map(str::trim) {
        if line.starts_with('[') {
            main = line == "[Desktop Entry]";
        }
        if main && let Some(key) = line.strip_prefix("Icon=") {
            return Some(key.trim()).filter(|v| !v.is_empty());
        }
    }
    None
}

// Only read metadata for the pinned applications. Never execute desktop entry text.
fn installed(id: &str) -> Option<PathBuf> {
    let roots = applications::roots();
    let file = roots
        .iter()
        .map(|r| r.join(format!("applications/{id}.desktop")))
        .find(|p| p.is_file())?;
    if file.metadata().ok()?.len() > 256 * 1024 {
        return None;
    }
    let entry = std::fs::read_to_string(file).ok()?;
    let key = icon_key(&entry)?;
    resolve_icon(&roots, key)
}
pub fn resolve_icon(roots: &[PathBuf], key: &str) -> Option<PathBuf> {
    if key.is_empty() {
        return None;
    }
    let path = Path::new(key);
    if path.is_absolute() {
        return path.is_file().then(|| path.to_owned());
    }
    if key.contains('/') {
        return None;
    }
    for dir in roots {
        for theme in ["hicolor", "Yaru", "Adwaita"] {
            let base = dir.join("icons").join(theme);
            if !base.is_dir() {
                continue;
            }
            for size in [
                "128x128", "96x96", "64x64", "256x256", "scalable", "48x48", "32x32",
            ] {
                let ext = if size == "scalable" { "svg" } else { "png" };
                let file = base.join(size).join("apps").join(format!("{key}.{ext}"));
                if file.is_file() {
                    return Some(file);
                }
            }
        }
        for ext in ["png", "svg"] {
            let p = dir.join(format!("pixmaps/{key}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn icon_for(code: char, n: f32) -> Div {
    app_tile(code, n, false)
}

pub fn preview(n: i32) -> Div {
    let mut shelf = row()
        .px(px(END_INSET as f32))
        .h(px(thickness(n) as f32))
        .rounded(px(RADIUS))
        .bg(rgba(0xfaf6ffb8))
        .border_1()
        .border_color(rgba(0xffffffcb))
        .shadow_md();
    for (code, _) in PINS {
        shelf = shelf.child(
            row()
                .w(px(pitch(n) as f32))
                .justify_center()
                .child(app_tile(code, face_size(n as f32), true)),
        )
    }
    shelf
}

fn app_tile(code: char, n: f32, in_dock: bool) -> Div {
    static CALCULATOR: OnceLock<Option<PathBuf>> = OnceLock::new();
    let tile = row().size(px(n)).justify_center();
    let cache = match code {
        'C' => Some(&CALCULATOR),
        _ => None,
    };
    if let Some(cache) = cache
        && let Some(path) = cache.get_or_init(|| installed(CALCULATOR_ID))
    {
        return tile.child(img(path.clone()).size_full().object_fit(ObjectFit::Contain));
    }
    // Keep installed artwork's own silhouette. Only Luma tiles get a shadow.
    let tile = if in_dock {
        let depth = (n / 35.).clamp(1., 2.);
        tile.rounded(px(n * 0.23)).shadow(vec![
            BoxShadow::new(px(0.), px(1.2 * depth), rgba(0x12183046).into())
                .blur_radius(px(3.4 * depth)),
        ])
    } else {
        tile.rounded(px(n * 0.26)).shadow_sm()
    };
    if code == 'F' || code == 'T' {
        let finder = code == 'F';
        let (top, bottom) = if finder {
            (0x73e7ff, 0x0063dc)
        } else {
            (0x3d445a, 0x10131f)
        };
        let face = tile
            .border_1()
            .border_color(rgba(0xffffff77))
            .bg(linear_gradient(
                153.,
                linear_color_stop(rgb(top), 0.),
                linear_color_stop(rgb(bottom), 1.),
            ));
        return if finder {
            face.child(mark(
                include_bytes!("../../../assets/brand/finder.svg"),
                n * 0.82,
            ))
        } else {
            face.child(
                svg()
                    .data(TERM)
                    .size(px(n * 0.71))
                    .text_color(rgb(0x9df8e8)),
            )
        };
    }
    let (glyph, top, bottom) = match code {
        'L' => (launcher::GRID, 0x758aff, 0x3946c9),
        'N' => (PEN, 0xac73ff, 0x5336df),
        'S' => (GEAR, 0x929eaf, 0x384456),
        'C' => (CALC, 0x494d6c, 0x202038),
        _ => (LOGO, 0x7680a4, 0x393b66),
    };
    tile.bg(linear_gradient(
        155.,
        linear_color_stop(rgb(top), 0.),
        linear_color_stop(rgb(bottom), 1.),
    ))
    .border_1()
    .border_color(rgba(0xffffff64))
    .child(mark(glyph, n * 0.61))
}

mod drag;
mod feedback;
#[path = "running.rs"]
mod running;
pub use running::Running;
const COUNT: usize = MAX_ITEMS;
pub struct Dock {
    desk: Entity<Desk>,
    drag: Option<drag::Drag>,
    skip_click: bool,
    shifts: [f32; COUNT],
    departure: f32,
    hover: Option<usize>,
    pointer: Option<f32>,
    launch: Option<(usize, Instant)>,
    levels: [f32; COUNT],
    last: Instant,
    layout: (settings::Edge, bool, i32, usize),
    context: Option<usize>,
    slide: f32,
    step: f32,
    hit_regions: Option<([Bounds<Pixels>; COUNT + 2], usize)>,
}
// Near an end the missing neighbors displace the magnified centers.
// Interpolate between settled centers and midpoints without feeding the
// previous frame's moving bounds back into the next frame.
fn focus(axis: f32, pitch: f32, gain: f32, count: usize) -> f32 {
    let last = (count - 1) as f32;
    let distance = axis.min(last * pitch - axis);
    if distance >= 2. * pitch || gain == 0. || count < 6 {
        return (axis / pitch).clamp(0., last);
    }
    let growth = |d| (gain * weight(0, Some(d))).round();
    let mut prev = -0.5 * (growth(1.) + growth(2.));
    let mut index = 0.;
    for (k, missing) in [growth(1.5) + growth(2.5), growth(2.), growth(2.5), 0.]
        .into_iter()
        .enumerate()
    {
        let next = ((k + 1) as f32 * pitch - missing) * 0.5;
        if distance <= next {
            index = (k as f32 + ((distance - prev) / (next - prev)).max(0.)) * 0.5;
            break;
        }
        prev = next;
    }
    if axis == distance {
        index
    } else {
        last - index
    }
}

fn face_size(slot: f32) -> f32 {
    (slot * 0.79).round()
}

fn weight(i: usize, pointer: Option<f32>) -> f32 {
    let Some(x) = pointer else {
        return 0.;
    };
    let t = (x - i as f32).abs() / 3.;
    if t >= 1. {
        return 0.;
    }
    (1. + (t * std::f32::consts::PI).cos()) * 0.5
}

impl Dock {
    fn anchor(edge: settings::Edge, auto: bool) -> (&'static str, Anchor) {
        use settings::Edge::*;
        match (edge, auto) {
            (Bottom, false) => ("luma-dock", Anchor::BOTTOM),
            (Bottom, true) => ("luma-dock-auto", Anchor::BOTTOM),
            (Left, false) => ("luma-dock-left", Anchor::LEFT),
            (Left, true) => ("luma-dock-left-auto", Anchor::LEFT),
            (Right, false) => ("luma-dock-right", Anchor::RIGHT),
            (Right, true) => ("luma-dock-right-auto", Anchor::RIGHT),
        }
    }
    fn layout(desk: &Desk, cx: &App) -> (settings::Edge, bool, i32, usize) {
        let p = &desk.prefs;
        let extent = cx
            .primary_display()
            .map(|d| {
                let bounds = d.bounds().size;
                f32::from(if p.edge == settings::Edge::Bottom {
                    bounds.width
                } else {
                    bounds.height
                }) as i32
            })
            .unwrap_or(800);
        let available = extent.max(dock_layout::width(MIN_SIZE)) - 2 * (PAD + END_INSET);
        let count = desk
            .running
            .items
            .len()
            .min((available / pitch(MIN_SIZE)) as usize);
        (
            p.edge,
            p.autohide,
            (p.pixels() as i32).min(available / count as i32 - SLOT_GAP),
            count,
        )
    }
    fn dimensions(edge: settings::Edge, n: i32, count: usize) -> (i32, i32) {
        if edge == settings::Edge::Bottom {
            (span(n, count), height(n))
        } else {
            (height(n) + SIDE_LABEL, span(n, count))
        }
    }
    pub fn open(desk: Entity<Desk>, cx: &mut App) {
        let p = &desk.read(cx).prefs;
        let (_, _, n, count) = Self::layout(desk.read(cx), cx);
        let (name, anchor) = Self::anchor(p.edge, p.autohide);
        let (w, h) = Self::dimensions(p.edge, n, count);
        let mut options = layer(name, anchor, w as f32, h as f32);
        // A layer without keyboard focus is always inactive to GPUI. Pace its
        // brief animations with the display, retaining thermal and power limits.
        options.inactive_frame_interval = None;
        if let WindowKind::LayerShell(ref mut l) = options.kind {
            l.exclusive_zone = Some(px(if p.autohide {
                0.
            } else {
                (height(n) - HEADROOM) as f32
            }));
        }
        cx.open_window(options, move |_, cx| cx.new(|cx| Dock::new(desk, cx)))
            .detach_and_log_err(cx);
    }
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let layout = Self::layout(desk.read(cx), cx);
        let appearance = |d: &Desk| {
            (
                d.prefs.clone(),
                d.glass,
                d.dock_visible,
                d.opened.clone(),
                d.running.revision,
            )
        };
        let mut last = appearance(desk.read(cx));
        cx.observe(&desk, move |_, desk, cx| {
            let next = appearance(desk.read(cx));
            if last != next {
                last = next;
                cx.notify();
            }
        })
        .detach();
        Self {
            desk,
            drag: None,
            skip_click: false,
            shifts: [0.; COUNT],
            departure: 0.,
            hover: None,
            context: None,
            pointer: None,
            launch: None,
            levels: [0.; COUNT],
            last: Instant::now(),
            layout,
            slide: if layout.1 { 0. } else { 1. },
            step: 1.,
            hit_regions: None,
        }
    }

    fn animate(&mut self, reduced: bool, window: &mut Window) -> [f32; COUNT] {
        if reduced {
            self.levels.fill(0.);
            self.launch = None;
            return [0.; COUNT];
        }
        let now = Instant::now();
        let dt = now
            .duration_since(self.last)
            .as_secs_f32()
            .clamp(0.001, 0.032);
        self.last = now;
        self.step = 1. - (-dt * 20.).exp();
        // Track lateral motion more closely than entry and exit. The current
        // levels survive a reversal, even halfway through a transition.
        let tracking =
            self.pointer.is_some() && self.levels[..self.layout.3].iter().any(|v| *v > 0.7);
        let rate = if tracking { 65. } else { 23. };
        let blend = 1. - (-dt * rate).exp();
        let mut moving = false;
        for (i, level) in self.levels[..self.layout.3].iter_mut().enumerate() {
            let target = weight(i, self.pointer);
            *level += (target - *level) * blend;
            if (target - *level).abs() < 0.01 {
                *level = target;
            } else {
                moving = true;
            }
        }
        let mut lift = [0.; COUNT];
        if let Some((i, start)) = self.launch {
            let t = now.duration_since(start).as_secs_f32() / 0.56;
            if t < 1. {
                lift[i] = if t < 0.62 {
                    21. * (t / 0.62 * std::f32::consts::PI).sin()
                } else {
                    6. * ((t - 0.62) / 0.38 * std::f32::consts::PI).sin()
                };
                moving = true;
            } else {
                self.launch = None;
            }
        }
        if moving {
            window.request_animation_frame();
        }
        lift
    }
}

fn shelf_colors(dark: bool, glass: bool, tint: u8) -> (u32, u32) {
    let tint = u32::from(tint.min(100));
    match (dark, glass) {
        (false, true) => (0xffffff00 | (24 + tint / 2), 0x8895b000 | (6 + tint / 2)),
        (true, true) => (0x34384900 | (110 + tint), 0x11131c00 | (134 + tint)),
        (false, false) => (0xf5f8ffc0, 0xc0c9dda8),
        (true, false) => (0x444857da, 0x22232ce0),
    }
}

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use settings::Edge;
        let desk = self.desk.read(cx);
        let layout = Self::layout(desk, cx);
        let (edge, auto, pixels, count) = layout;
        let n = pixels as f32;
        if self.layout != layout {
            let entity = self.desk.clone();
            cx.defer(move |cx| Self::open(entity, cx));
            window.remove_window();
            return base();
        }
        if self
            .drag
            .as_ref()
            .is_some_and(|d| d.revision != desk.running.revision)
        {
            self.drag = None;
            self.skip_click = true;
        }
        let vertical = edge != Edge::Bottom;
        let visible = self.drag.is_some() || !auto || desk.dock_visible;
        let reduced = desk.prefs.reduce_motion;
        let peak = if desk.prefs.magnify {
            desk.prefs.peak.clamp(n as u8, 96) as f32
        } else {
            n
        };
        if peak == n || reduced {
            self.pointer = None;
            self.levels.fill(0.);
        }
        if !window.is_window_hovered() || !visible || self.drag.as_ref().is_some_and(|d| d.moving) {
            self.context = None;
            self.pointer = None;
            self.hover = None
        }
        let lift = self.animate(reduced, window);
        let desk = self.desk.read(cx);
        let goal = if visible { 1. } else { 0. };
        if reduced || (self.slide - goal).abs() < 0.01 {
            self.slide = goal
        } else {
            self.slide += (goal - self.slide) * self.step;
            window.request_animation_frame();
        }
        if self.slide == 0. {
            return base();
        }
        let (w, h) = Self::dimensions(edge, n as i32, count);
        let (x, y, sw, sh) = shelf(Self::anchor(edge, auto).0, w, h).unwrap();
        let depth = thickness(pixels) as f32;
        let step = pitch(pixels) as f32;
        let first = END_INSET as f32 + step * 0.5;
        let inset = (depth - face_size(n)) * 0.5;
        let shift = (1. - self.slide) * (depth + GUTTER as f32);
        let x = x as f32
            + if vertical {
                if edge == Edge::Left { -shift } else { shift }
            } else {
                0.
            };
        let y = y as f32 + if vertical { 0. } else { shift };
        let gain = (peak - n).min(PAD as f32);
        // Only the visible items contribute to the layer and hit geometry.
        let mut extra = [0.; COUNT];
        let mut total = 0.;
        for (width, level) in extra[..count].iter_mut().zip(self.levels.iter()) {
            *width = (gain * level).round();
            total += *width;
        }
        let expansion = (total * 0.5).round().min(PAD as f32);
        let (ex, ey) = if vertical {
            (0., expansion)
        } else {
            (expansion, 0.)
        };
        // A single shaded quad over the compositor backdrop. Keep contrast
        // when the moving layer is outside the blur region.
        let dark = desk.prefs.is_dark(window);
        let (top, bottom) = shelf_colors(dark, desk.glass && self.slide == 1., desk.prefs.tint);
        let tile = div()
            .absolute()
            .left(px(x - ex))
            .top(px(y - ey))
            .w(px(sw as f32 + 2. * ex))
            .h(px(sh as f32 + 2. * ey))
            .rounded(px(RADIUS))
            .bg(linear_gradient(
                180.,
                linear_color_stop(rgba(top), 0.),
                linear_color_stop(rgba(bottom), 1.),
            ))
            .border_1()
            .border_color(rgba(if dark { 0xffffff4c } else { 0xffffffba }))
            .shadow(vec![
                BoxShadow::new(px(0.), px(2.), rgba(0x10132936).into())
                    .blur_radius(px(7.))
                    .spread_radius(px(-1.)),
            ]);
        let mut stage = base().relative().child(tile).child(self.capture(cx));
        // The first rectangle describes the shelf. Raised icons add their own
        // hit targets without blocking the transparent space between them.
        let shelf_bounds = Bounds::new(
            point(px(x - ex), px(y - ey)),
            size(px(sw as f32 + 2. * ex), px(sh as f32 + 2. * ey)),
        );
        let mut regions = [shelf_bounds; COUNT + 2];
        let mut region_count = count + 1;

        let mut displacement = -total * 0.5;
        // A tile can move under a stationary pointer. Resolve the label from
        // this frame's exact click regions, not the previous mouse event.
        let mouse = window.mouse_position();
        let mut hovered = None;
        for i in 0..count {
            let item = &desk.running.items[i];
            let code = item.code;
            let active = item.open;
            let pinnable = item.can_pin();
            let drag = self.drag.as_ref().filter(|d| d.moving);
            let goal = drag.map_or(0., |d| d.offset(i)) * step;
            let shift = &mut self.shifts[i];
            if reduced || (*shift - goal).abs() < 0.25 {
                *shift = goal
            } else {
                *shift += (goal - *shift) * self.step;
                window.request_animation_frame()
            }
            let center = first + i as f32 * step + displacement + extra[i] * 0.5 + *shift;
            displacement += extra[i];
            let slot = step + extra[i];
            let size = face_size(n + extra[i]);
            let offset = lift[i] + (self.levels[i] * 4.).round();
            let along = center - size * 0.5;
            let cross = if edge == Edge::Left {
                inset + offset
            } else {
                depth - inset - offset - size
            };
            let (dx, dy) = if vertical {
                (cross, along)
            } else {
                (along, cross)
            };
            let face = item
                .entry
                .as_ref()
                .map_or_else(|| app_tile(code, size, true), |e| e.face(size));
            if drag.is_none_or(|d| d.source != i) {
                stage = stage.child(face.absolute().left(px(x + dx)).top(px(y + dy)));
            }
            if active && desk.prefs.indicators && drag.is_none_or(|d| d.source != i) {
                let edge_pos = if edge == Edge::Left { 6. } else { depth - 6. };
                let (dx, dy) = if vertical {
                    (edge_pos, center)
                } else {
                    (center, edge_pos)
                };
                stage = stage.child(
                    div()
                        .absolute()
                        .left(px(x + dx - 2.))
                        .top(px(y + dy - 2.))
                        .size(px(4.))
                        .rounded_full()
                        .bg(rgba(if dark { 0xffffffe0 } else { 0x202737bf })),
                );
            }
            let bounce = desk.prefs.bounce;
            // Adjacent slots share one boundary. Only the painted area
            // above the shelf extends the target towards the desktop.
            let start = center - slot * 0.5;
            let outside = cross.min(0.);
            let reach = (cross + size).max(depth) - outside;
            let bounds = if vertical {
                Bounds::new(
                    point(px(x + outside), px(y + start)),
                    gpui::size(px(reach), px(slot)),
                )
            } else {
                Bounds::new(
                    point(px(x + start), px(y + outside)),
                    gpui::size(px(slot), px(reach)),
                )
            };
            if self.hover.is_some() && bounds.contains(&mouse) {
                hovered = Some((i, center));
            }
            regions[i + 1] = bounds;
            stage = stage.child(
                div()
                    .id(i)
                    .absolute()
                    .left(bounds.origin.x)
                    .top(bounds.origin.y)
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                            s.context = None;
                            s.skip_click = false;
                            s.departure = 0.;
                            s.drag = drag::Drag::begin(i, e.position, s.desk.read(cx));
                            cx.notify()
                        }),
                    )
                    .on_mouse_move(cx.listener(move |s, _, w, cx| {
                        if s.drag.is_some() {
                            return;
                        }
                        let pos = w.mouse_position();
                        let axis = f32::from(if vertical { pos.y } else { pos.x });
                        let pointer = (gain > 0. && !reduced)
                            .then(|| focus(axis - PAD as f32 - first, step, gain, count));
                        if w.is_window_hovered() && (s.pointer != pointer || s.hover != Some(i)) {
                            s.pointer = pointer;
                            s.hover = Some(i);
                            cx.notify()
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |s, _, _, cx| {
                            s.context = (pinnable && s.context != Some(i)).then_some(i);
                            s.hover = Some(i);
                            cx.notify();
                        }),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.context = None;
                        if s.skip_click {
                            return;
                        }
                        if !active && bounce {
                            s.launch = Some((i, Instant::now()))
                        }
                        if code == 'A' {
                            s.desk.update(cx, |d, cx| {
                                if let Some(item) = d.running.items.get(i) {
                                    item.select(cx);
                                }
                            });
                            cx.notify();
                            return;
                        }
                        let action = match code {
                            'L' => Action::Applications,
                            'F' => Action::Finder,
                            'N' => Action::Show,
                            'T' => Action::Terminal,
                            'C' => Action::Calculator,
                            _ => Action::Settings,
                        };
                        s.desk.update(cx, |d, cx| d.action(action, cx));
                        cx.notify()
                    })),
            );
        }
        if let Some(drag) = self.drag.as_ref().filter(|d| d.moving) {
            let item = &desk.running.items[drag.source];
            let end = if drag.remove { 1. } else { 0. };
            if reduced || (self.departure - end).abs() < 0.01 {
                self.departure = end;
            } else {
                self.departure += (end - self.departure) * self.step;
                window.request_animation_frame();
            }
            let side = face_size(n)
                * if reduced {
                    1.
                } else {
                    1.08 - self.departure * 0.32
                };
            let left = (f32::from(drag.at.x) - side / 2.).clamp(0., w as f32 - side);
            let top = (f32::from(drag.at.y) - side / 2.).clamp(0., h as f32 - side);
            let face = item
                .entry
                .as_ref()
                .map_or_else(|| app_tile(item.code, side, true), |e| e.face(side));
            stage = stage.child(
                face.absolute()
                    .left(px(left))
                    .top(px(top))
                    .opacity(1. - self.departure * 0.55),
            );
            if drag.remove {
                let label = div()
                    .absolute()
                    .px(px(9.))
                    .py(px(4.))
                    .rounded(px(10.))
                    .text_size(px(13.))
                    .bg(rgba(0x22242aed))
                    .text_color(white())
                    .shadow_sm()
                    .child(ui().remove_dock.as_str());
                stage = stage.child(if vertical {
                    label
                        .top(px(top))
                        .left(px((left + side + 5.).min(w as f32 - 145.)))
                } else {
                    label
                        .left(px((left + side / 2. - 62.).clamp(0., w as f32 - 140.)))
                        .top(px(top + side + 5.))
                });
            }
        } else if let Some(i) = self.context {
            if let Some(item) = desk.running.items.get(i).filter(|item| item.can_pin()) {
                let pin = (!item.pinned).then_some(COUNT);
                let id = item.id.clone();
                let along = PAD as f32 + first + i as f32 * step;
                let (mx, my) = match edge {
                    Edge::Bottom => ((along - 88.).clamp(0., w as f32 - 176.), 20.),
                    Edge::Left => (n + 34., along - 20.),
                    Edge::Right => (w as f32 - n - 210., along - 20.),
                };
                // Include the gap to the shelf while the menu is open.
                regions[region_count] = if vertical {
                    Bounds::new(
                        point(px(mx - if edge == Edge::Left { 8. } else { 0. }), px(my)),
                        size(px(184.), px(40.)),
                    )
                } else {
                    Bounds::new(
                        point(px(mx), px(my)),
                        size(px(176.), px(HEADROOM as f32 - my + 1.)),
                    )
                };
                region_count += 1;
                stage = stage.child(
                    row()
                        .id("pin-toggle")
                        .absolute()
                        .left(px(mx))
                        .top(px(my))
                        .w(px(176.))
                        .h(px(40.))
                        .justify_center()
                        .occlude()
                        .rounded(px(12.))
                        .bg(rgba(0xfafafffa))
                        .text_size(px(13.))
                        .shadow_lg()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(0x1379ec)).text_color(white()))
                        .child(if item.pinned {
                            ui().remove_dock.as_str()
                        } else {
                            ui().keep_dock.as_str()
                        })
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.change(&id, pin, cx);
                        })),
                );
            }
        } else if let Some((i, hover_center)) = hovered {
            let along = PAD as f32 + hover_center;
            let rise = face_size(n + extra[i]) + lift[i] + (self.levels[i] * 4.).round();
            let extent = inset + rise + 10.;
            let label = div()
                .px(px(9.))
                .py(px(4.))
                .text_size(px(13.))
                .rounded(px(8.))
                .text_color(rgb(if dark { 0xf9f9fc } else { INK }))
                .bg(rgba(if dark { 0x272830f5 } else { 0xfffcfff2 }))
                .shadow_sm()
                .max_w(px(160.))
                .truncate()
                .child(SharedString::from(desk.running.items[i].label().to_owned()));
            let slot = row().absolute();
            let slot = match edge {
                Edge::Bottom => slot
                    .left(px((along - 72.).clamp(0., w as f32 - 144.)))
                    .top(px((HEADROOM as f32 + depth - extent - 29.).max(0.)))
                    .w(px(144.))
                    .justify_center(),
                Edge::Left => slot.left(px(x + extent)).top(px(along - 14.)),
                Edge::Right => slot.right(px(extent + GUTTER as f32)).top(px(along - 14.)),
            };
            stage = stage.child(slot.child(label))
        }
        if self.hit_regions != Some((regions, region_count)) {
            window.set_input_region(Some(&regions[..region_count]));
            self.hit_regions = Some((regions, region_count));
        }
        stage
    }
}
#[::core::prelude::v1::test]
fn icon_is_scoped_to_main_entry() {
    assert_eq!(
        icon_key("[Desktop Entry]\nIcon=org.app\n[Desktop Action New]\nIcon=other"),
        Some("org.app")
    );
    assert_eq!(
        icon_key("[Desktop Entry]\nName=App\n[Desktop Action New]\nIcon=other"),
        None
    );
}
#[::core::prelude::v1::test]
fn magnification_falls_off_symmetrically() {
    assert_eq!(weight(1, Some(2.)), weight(3, Some(2.)));
    assert!(weight(1, Some(2.)) < weight(2, Some(2.)));
    assert_eq!(weight(1, Some(1.5)), weight(2, Some(1.5)));
    assert_eq!(weight(0, None), 0.);
}

#[::core::prelude::v1::test]
fn wave_matches_visible_midpoints() {
    for (n, peak) in [(20., 86.), (35., 80.), (54., 96.), (72., 72.)] {
        let pitch = pitch(n as i32) as f32;
        let gain = peak - n;
        for count in [6, 12, COUNT] {
            for i in 0..count - 1 {
                let index = i as f32 + 0.5;
                let growth = |j| (gain * weight(j, Some(index))).round();
                let left: f32 = (0..=i).map(growth).sum();
                let right: f32 = (i + 1..count).map(growth).sum();
                let axis = index * pitch + (left - right) * 0.5;
                assert!((focus(axis, pitch, gain, count) - index).abs() < 0.001);
            }
        }
    }
}

#[::core::prelude::v1::test]
fn focus_is_continuous_and_reversible() {
    let mut previous = 0.;
    for x in -200..1200 {
        let axis = x as f32 * 0.25;
        let current = focus(axis, 37., 45., 6);
        assert!((0.0..0.01).contains(&(current - previous)));
        assert!((current + focus(185. - axis, 37., 45., 6) - 5.).abs() < 0.001);
        previous = current;
    }
    assert_eq!(previous, 5.);
}

#[::core::prelude::v1::test]
fn glass_tint_preserves_transparency_and_fallback() {
    for dark in [false, true] {
        let (mut a, mut b) = (0, 0);
        for tint in 0..=100 {
            let (top, bottom) = shelf_colors(dark, true, tint);
            let (x, y) = (top & 255, bottom & 255);
            assert!(x >= a && y >= b && x < 255 && y < 255);
            (a, b) = (x, y);
        }
        assert_eq!(shelf_colors(dark, true, 255), shelf_colors(dark, true, 100));
        assert_eq!(shelf_colors(dark, false, 0), shelf_colors(dark, false, 100));
    }
}

#[::core::prelude::v1::test]
fn reference_face_sizes() {
    let sizes = [0, 1, 2, 3].map(|i| face_size(35. + (45. * weight(i, Some(0.))).round()));
    assert_eq!(sizes, [63., 55., 36., 28.]);
    assert_eq!(focus(-22.5, 37., 45., 6), 0.);
}
