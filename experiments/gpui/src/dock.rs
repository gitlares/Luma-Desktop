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
    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
    {
        roots.push(home);
    }
    let dirs = std::env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    roots.extend(std::env::split_paths(&dirs).filter(|p| p.is_absolute()));
    let file = roots
        .iter()
        .map(|r| r.join(format!("applications/{id}.desktop")))
        .find(|p| p.is_file())?;
    if file.metadata().ok()?.len() > 256 * 1024 {
        return None;
    }
    let entry = std::fs::read_to_string(file).ok()?;
    let key = icon_key(&entry)?;
    let path = Path::new(key);
    if path.is_absolute() {
        return path.is_file().then(|| path.to_owned());
    }
    if key.contains('/') {
        return None;
    }
    for dir in &roots {
        for size in ["scalable", "256x256", "128x128", "96x96", "64x64", "48x48"] {
            let ext = if size == "scalable" { "svg" } else { "png" };
            let p = dir.join(format!("icons/hicolor/{size}/apps/{key}.{ext}"));
            if p.is_file() {
                return Some(p);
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
    static CALCULATOR: OnceLock<Option<PathBuf>> = OnceLock::new();
    let tile = row().size(px(n)).justify_center();
    let cache = match code {
        'C' => Some(&CALCULATOR),
        _ => None,
    };
    if let Some(cache) = cache
        && let Some(path) = cache.get_or_init(|| installed(PINS.iter().find(|p| p.0 == code)?.1))
    {
        return tile.child(img(path.clone()).size_full().object_fit(ObjectFit::Contain));
    }
    if code == 'F' || code == 'T' {
        let finder = code == 'F';
        let (top, bottom) = if finder {
            (0x73e7ff, 0x0063dc)
        } else {
            (0x3d445a, 0x10131f)
        };
        let face = tile
            .rounded(px(n * 0.26))
            .border_1()
            .border_color(rgba(0xffffff77))
            .shadow_sm()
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
        'N' => (PEN, 0xac73ff, 0x5336df),
        'S' => (GEAR, 0x929eaf, 0x384456),
        'C' => (CALC, 0x494d6c, 0x202038),
        _ => (LOGO, 0x7680a4, 0x393b66),
    };
    tile.rounded(px(n * 0.26))
        .bg(linear_gradient(
            155.,
            linear_color_stop(rgb(top), 0.),
            linear_color_stop(rgb(bottom), 1.),
        ))
        .border_1()
        .border_color(rgba(0xffffff64))
        .shadow_sm()
        .child(mark(glyph, n * 0.61))
}

const COUNT: usize = PINS.len();
pub struct Dock {
    desk: Entity<Desk>,
    hover: Option<usize>,
    launch: Option<(usize, Instant)>,
    levels: [f32; COUNT],
    last: Instant,
}
fn weight(i: usize, hover: Option<usize>) -> f32 {
    match hover.map(|h| i.abs_diff(h)) {
        Some(0) => 1.,
        Some(1) => 0.32,
        _ => 0.,
    }
}

impl Dock {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let appearance = |d: &Desk| {
            (
                d.prefs.pixels(),
                d.glass,
                d.prefs.reduce_motion,
                d.opened.clone(),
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
            hover: None,
            launch: None,
            levels: [0.; COUNT],
            last: Instant::now(),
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
        let mut moving = false;
        for (i, level) in self.levels.iter_mut().enumerate() {
            let target = weight(i, self.hover);
            *level += (target - *level) * (1. - (-dt * 23.).exp());
            if (target - *level).abs() < 0.01 {
                *level = target;
            } else {
                moving = true;
            }
        }
        let mut lift = [0.; COUNT];
        if let Some((i, start)) = self.launch {
            let t = now.duration_since(start).as_secs_f32() / 0.38;
            if t < 1. {
                lift[i] = 14. * (t * std::f32::consts::PI).sin();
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

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI may replay the last pointer position after an animation frame.
        // A Wayland leave invalidates that position even without a final motion.
        if !window.is_window_hovered() {
            self.hover = None;
        }
        let lift = self.animate(self.desk.read(cx).prefs.reduce_motion, window);
        let desk = self.desk.read(cx);
        let n = desk.prefs.pixels();
        let w = width(n as i32) as f32;
        let bounds = size(px(w), px(height(n as i32) as f32));
        if window.viewport_size() != bounds {
            window.resize(bounds);
        }
        let mut stage = base().relative().child(
            div()
                .absolute()
                .top(px(HEADROOM as f32))
                .w_full()
                .h(px(n + 20.))
                .rounded(px(RADIUS))
                .bg(rgba(if desk.glass { 0xfaf6ff30 } else { 0xfaf6ffb8 }))
                .border_1()
                .border_color(rgba(0xffffffbb))
                .shadow_md(),
        );
        let mut targets = row().absolute().top(px(HEADROOM as f32)).left(px(4.));
        for (i, (code, _)) in PINS.into_iter().enumerate() {
            let active = desk.opened.contains(code);
            let center = 10. + n * 0.5 + i as f32 * (n + 12.);
            let zoom = self.levels[i];
            let size = n + (n * 0.31 * zoom).round();
            let bottom = GUTTER as f32 + 10.;
            stage = stage.child(
                div()
                    .absolute()
                    .left(px(center - size * 0.5))
                    .bottom(px(bottom + lift[i] + (zoom * 3.).round()))
                    .child(icon_for(code, size)),
            );
            if active {
                stage = stage.child(
                    div()
                        .absolute()
                        .bottom(px(GUTTER as f32 + 3.))
                        .left(px(center - 2.5))
                        .size(px(5.))
                        .rounded_full()
                        .bg(rgb(0x231e37))
                        .border_1()
                        .border_color(rgba(0xffffffdd)),
                );
            }
            targets = targets.child(
                div()
                    .id(i)
                    .w(px(n + 12.))
                    .h(px(n + 20.))
                    .cursor_pointer()
                    .on_mouse_move(cx.listener(move |s, _, window, cx| {
                        if window.is_window_hovered() && s.hover != Some(i) {
                            s.hover = Some(i);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if !active {
                            s.launch = Some((i, Instant::now()));
                        }
                        let action = match code {
                            'F' => Action::Finder,
                            'N' => Action::Show,
                            'T' => Action::Terminal,
                            'C' => Action::Calculator,
                            _ => Action::Settings,
                        };
                        s.desk.update(cx, |d, cx| d.action(action, cx));
                        cx.notify();
                    })),
            );
        }
        if let Some(i) = self.hover {
            let x = (10. + n * 0.5 + i as f32 * (n + 12.) - 70.).clamp(0., w - 140.);
            stage = stage.child(
                row()
                    .absolute()
                    .top(px(1.))
                    .left(px(x))
                    .w(px(140.))
                    .justify_center()
                    .child(
                        div()
                            .px(px(9.))
                            .py(px(4.))
                            .text_size(px(13.))
                            .rounded(px(8.))
                            .bg(rgba(0xfffcfff2))
                            .shadow_sm()
                            .child(label(PINS[i].0)),
                    ),
            );
        }
        stage.child(targets)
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
    assert_eq!(weight(1, Some(2)), weight(3, Some(2)));
    assert!(weight(1, Some(2)) < weight(2, Some(2)));
    assert_eq!(weight(0, None), 0.);
}
