//! Display policy shared by the physical and virtual outputs: what is connected, how displays
//! are arranged, what was saved for that combination, and the trial that undoes a mode nobody
//! confirms. Nothing here talks to the kernel.
use super::*;
use display::Candidate;
use std::{fmt, fs, path::Path};

pub const SCALES: [f64; 5] = [1., 1.25, 1.5, 1.75, 2.];
/// An unreadable picture goes away by itself after this time.
const PATIENCE: Duration = Duration::from_secs(15);
pub type Rect = Rectangle<i32, Logical>;

/// Written as `1920x1080@60000 1.5`, or `auto` when Luma picks the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub size: (i32, i32),
    pub mhz: i32,
    pub scale: Option<f64>,
}
impl Setting {
    fn parse(mode: &str, scale: &str) -> Option<Self> {
        let (size, mhz) = mode.split_once('@')?;
        let scale = match scale {
            "auto" => None,
            s => Some(s.parse().ok().filter(|s| SCALES.contains(s))?),
        };
        Some(Self {
            size: display::dimensions(size).ok()?,
            mhz: mhz.parse().ok().filter(|n| *n > 0)?,
            scale,
        })
    }
}
impl fmt::Display for Setting {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}x{}@{} ", self.size.0, self.size.1, self.mhz)?;
        match self.scale {
            Some(s) => write!(f, "{s}"),
            None => f.write_str("auto"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// Holds the menu bar and the Dock. Its corner is the origin of the desktop.
    Main,
    Extended,
    /// Repeats the main display.
    Mirror,
}
/// One display in use. Written as `NAME ROLE X,Y MODE SCALE`.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub role: Role,
    pub at: (i32, i32),
    pub setting: Setting,
}
impl Part {
    fn parse(text: &str) -> Option<Self> {
        let words: Vec<_> = text.split_whitespace().collect();
        let [name, role, at, mode, scale] = words[..] else {
            return None;
        };
        let (x, y) = at.split_once(',')?;
        let near = |n: &str| n.parse().ok().filter(|n: &i32| n.abs() <= 65536);
        Some(Self {
            name: name.into(),
            role: match role {
                "main" => Role::Main,
                "extended" => Role::Extended,
                "mirror" => Role::Mirror,
                _ => return None,
            },
            at: (near(x)?, near(y)?),
            setting: Setting::parse(mode, scale)?,
        })
    }
    fn list(text: &str) -> Option<Vec<Self>> {
        text.split(';').map(Self::parse).collect()
    }
}
impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Role::Main => "main",
            Role::Extended => "extended",
            Role::Mirror => "mirror",
        })
    }
}
impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (x, y) = self.at;
        write!(f, "{} {} {x},{y} {}", self.name, self.role, self.setting)
    }
}
fn join(parts: &[Part]) -> String {
    let parts: Vec<_> = parts.iter().map(Part::to_string).collect();
    parts.join(";")
}

#[derive(Clone)]
pub struct Connected {
    /// Connector name, such as HDMI-A-1.
    pub name: String,
    /// The connector and the physical size, to tell apart displays used on the same connector.
    pub key: String,
    /// What the display calls itself. Empty when it does not say.
    pub label: String,
    pub built_in: bool,
    pub mm: (i32, i32),
    pub modes: Vec<Candidate>,
}
impl Connected {
    fn native(&self) -> Option<Setting> {
        let i = display::choose(self.modes.iter().copied(), None, None)?;
        Some(Setting {
            size: self.modes[i].size,
            mhz: self.modes[i].mhz,
            scale: None,
        })
    }
    fn supports(&self, s: &Setting) -> bool {
        self.modes.iter().any(|m| (m.size, m.mhz) == (s.size, s.mhz))
    }
}
/// Progressive modes that fit Luma's own windows, largest first and without repeats.
pub fn usable(modes: impl Iterator<Item = Candidate>) -> Vec<Candidate> {
    let mut list: Vec<Candidate> = vec![];
    for m in modes.filter(|m| m.mhz > 0 && m.progressive) {
        match list.iter_mut().find(|o| (o.size, o.mhz) == (m.size, m.mhz)) {
            Some(same) => same.preferred |= m.preferred,
            None => list.push(m),
        }
    }
    // A very small display still gets its only mode.
    if list.iter().any(|m| m.size.0 >= 800 && m.size.1 >= 600) {
        list.retain(|m| m.size.0 >= 800 && m.size.1 >= 600);
    }
    list.sort_by_key(|m| std::cmp::Reverse((m.size.0 * m.size.1, m.size.0, m.mhz)));
    list
}
/// The product name in an EDID block, which monitors send as a text descriptor.
#[cfg(any(feature = "monitor", test))]
pub fn product(edid: &[u8]) -> Option<String> {
    let text = edid
        .get(54..126)?
        .chunks_exact(18)
        .find(|d| d[..5] == [0, 0, 0, 0xfc, 0])?;
    let name: String = text[5..]
        .iter()
        .take_while(|b| **b != b'\n')
        .filter(|b| (0x20..0x7f).contains(*b))
        .map(|b| *b as char)
        .collect();
    Some(name.trim().to_owned()).filter(|n| !n.is_empty())
}

pub fn scale_of(setting: &Setting, mm: (i32, i32)) -> f64 {
    let automatic = || {
        let forced = forced_scale().ok().flatten();
        forced.unwrap_or_else(|| display::automatic_scale(setting.size, mm))
    };
    setting.scale.unwrap_or_else(automatic)
}
fn logical(size: (i32, i32), scale: f64) -> (i32, i32) {
    let side = |n: i32| (f64::from(n) / scale).round() as i32;
    (side(size.0), side(size.1))
}

/// Makes a layout valid: one main display at the origin and the others touching without overlap.
/// Returns nothing when no display in it can be used.
pub fn arrange(wanted: &[Part], displays: &[Connected]) -> Option<Vec<Part>> {
    let mut parts: Vec<(Part, (i32, i32))> = vec![];
    for p in wanted {
        let Some(d) = displays.iter().find(|d| d.name == p.name) else {
            continue;
        };
        if parts.iter().any(|(o, _)| o.name == p.name) {
            continue;
        }
        let mut p = p.clone();
        if !d.supports(&p.setting) {
            let Some(native) = d.native() else { continue };
            p.setting = native;
        }
        let size = logical(p.setting.size, scale_of(&p.setting, d.mm));
        parts.push((p, size));
    }
    let main = parts
        .iter()
        .position(|(p, _)| p.role == Role::Main)
        .or_else(|| parts.iter().position(|(p, _)| p.role == Role::Extended))
        .or_else(|| (!parts.is_empty()).then_some(0))?;
    let (mut first, size) = parts.remove(main);
    first.role = Role::Main;
    let origin = std::mem::take(&mut first.at);
    for (p, _) in &mut parts {
        p.at = (p.at.0 - origin.0, p.at.1 - origin.1);
        if p.role == Role::Main {
            p.role = Role::Extended;
        }
    }
    // Place the nearest first, so that a row of displays keeps its order.
    parts.sort_by_key(|(p, _)| (p.role == Role::Mirror, p.at.0.abs() + p.at.1.abs()));
    let mut placed = vec![Rect::from_size(size.into())];
    let mut done = vec![first];
    for (mut p, size) in parts {
        if p.role == Role::Mirror {
            p.at = (0, 0);
        } else {
            let r = snap(Rect::new(p.at.into(), size.into()), &placed);
            p.at = (r.loc.x, r.loc.y);
            placed.push(r);
        }
        done.push(p);
    }
    Some(done)
}
/// The closest position beside another display that overlaps none.
fn snap(wanted: Rect, placed: &[Rect]) -> Rect {
    let (w, h) = (wanted.size.w, wanted.size.h);
    let mut best: Option<(i64, Rect)> = None;
    for r in placed {
        let (left, top) = (r.loc.x, r.loc.y);
        let (right, bottom) = (left + r.size.w, top + r.size.h);
        // Share a stretch of the edge that a pointer can find.
        let share = |near: i32, far: i32, own: i32, at: i32, other: i32| {
            let min = own.min(other) / 4;
            at.clamp(near - own + min, far - min)
        };
        let y = share(top, bottom, h, wanted.loc.y, r.size.h);
        let x = share(left, right, w, wanted.loc.x, r.size.w);
        for at in [(left - w, y), (right, y), (x, top - h), (x, bottom)] {
            let moved = Rect::new(at.into(), wanted.size);
            if placed.iter().any(|o| o.overlaps(moved)) {
                continue;
            }
            let (dx, dy) = (
                i64::from(at.0 - wanted.loc.x),
                i64::from(at.1 - wanted.loc.y),
            );
            let far = dx * dx + dy * dy;
            if best.as_ref().is_none_or(|(d, _)| far < *d) {
                best = Some((far, moved));
            }
        }
    }
    best.map_or(wanted, |(_, r)| r)
}

/// Confirmed layouts, one line per combination of displays, written with their keys.
#[derive(Default)]
pub struct Saved(Vec<Vec<Part>>);
impl Saved {
    fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))?;
        Some(base.join("luma/displays"))
    }
    fn parse(text: &str) -> Self {
        Self(text.lines().filter_map(Part::list).collect())
    }
    pub fn load() -> Self {
        let text = Self::path().and_then(|p| fs::read_to_string(p).ok());
        Self::parse(&text.unwrap_or_default())
    }
    /// The layout saved for exactly these displays, or else the default one.
    pub fn layout(&self, displays: &[Connected]) -> Vec<Part> {
        let same = self.0.iter().find(|parts| {
            parts.len() == displays.len()
                && displays.iter().all(|d| parts.iter().any(|p| p.name == d.key))
        });
        let wanted = match same {
            Some(parts) => {
                let named = |p: &Part| {
                    let d = displays.iter().find(|d| d.key == p.name)?;
                    Some(Part {
                        name: d.name.clone(),
                        ..p.clone()
                    })
                };
                parts.iter().filter_map(named).collect()
            }
            None => self.default_layout(displays),
        };
        arrange(&wanted, displays).unwrap_or_default()
    }
    /// Someone who plugs in a monitor wants to see the desktop there, so it becomes the main
    /// display and the built-in one extends it on the left.
    fn default_layout(&self, displays: &[Connected]) -> Vec<Part> {
        let mut order: Vec<_> = displays.iter().collect();
        order.sort_by_key(|d| d.built_in);
        let mut parts = vec![];
        let mut right = 0;
        for d in order {
            let used = self.0.iter().rev().flatten().find(|p| p.name == d.key);
            let Some(setting) = used
                .map(|p| p.setting)
                .filter(|s| d.supports(s))
                .or_else(|| d.native())
            else {
                continue;
            };
            let (w, _) = logical(setting.size, scale_of(&setting, d.mm));
            let first = parts.is_empty();
            parts.push(Part {
                name: d.name.clone(),
                role: if first { Role::Main } else { Role::Extended },
                at: (if d.built_in && !first { -w } else { right }, 0),
                setting,
            });
            if !d.built_in || first {
                right += w;
            }
        }
        parts
    }
    fn set(&mut self, layout: Vec<Part>) {
        let same = |old: &Vec<Part>| {
            old.len() == layout.len()
                && layout.iter().all(|p| old.iter().any(|o| o.name == p.name))
        };
        self.0.retain(|old| !same(old));
        self.0.push(layout);
    }
    fn text(&self) -> String {
        self.0.iter().map(|parts| join(parts) + "\n").collect()
    }
    fn remember(layout: &[Part], displays: &[Connected]) -> Result<()> {
        let path = Self::path().ok_or("Missing configuration folder")?;
        let mut all = Self::load();
        let keyed = |p: &Part| {
            let d = displays.iter().find(|d| d.name == p.name)?;
            Some(Part {
                name: d.key.clone(),
                ..p.clone()
            })
        };
        all.set(layout.iter().filter_map(keyed).collect());
        fs::create_dir_all(path.parent().unwrap())?;
        replace_file(&path, &all.text())?;
        Ok(())
    }
}
pub(super) fn replace_file(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)
}

/// The picture one display shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub role: Role,
    pub at: (i32, i32),
    pub mode: Mode,
    pub mm: (i32, i32),
    pub scale: f64,
}

/// The physical outputs, or virtual ones that only change their buffers.
pub trait Screen {
    fn connected(&self) -> &[Connected];
    /// Displays in use. The main one comes first. Empty while none is connected.
    fn layout(&self) -> &[Part];
    /// Expects a layout that `arrange` returned.
    fn apply(&mut self, layout: Vec<Part>) -> Result<()>;
    /// Whether displays came, went or changed since the last call.
    fn take_news(&mut self) -> bool;
    fn looks(&self) -> Vec<Look> {
        let look = |p: &Part| {
            let d = self.connected().iter().find(|d| d.name == p.name)?;
            Some(Look {
                name: p.name.clone(),
                role: p.role,
                at: p.at,
                mode: Mode {
                    size: p.setting.size.into(),
                    refresh: p.setting.mhz,
                },
                mm: d.mm,
                scale: scale_of(&p.setting, d.mm),
            })
        };
        self.layout().iter().filter_map(look).collect()
    }
}
fn describe(screen: &dyn Screen, left: Option<u64>) -> String {
    use fmt::Write;
    let mut out = String::new();
    for d in screen.connected() {
        let used = screen.layout().iter().find(|p| p.name == d.name);
        let Some(setting) = used.map(|p| p.setting).or_else(|| d.native()) else {
            continue;
        };
        let place = if d.built_in { "built-in" } else { "external" };
        let role = used.map_or("off".into(), |p| p.role.to_string());
        let (x, y) = used.map_or((0, 0), |p| p.at);
        let automatic = scale_of(&Setting { scale: None, ..setting }, d.mm);
        let _ = writeln!(out, "display {} {place} {role} {x},{y} {}", d.name, d.label);
        let _ = writeln!(out, "now {setting} {automatic}");
        for m in &d.modes {
            let native = if m.preferred { " native" } else { "" };
            let _ = writeln!(out, "mode {}x{}@{}{native}", m.size.0, m.size.1, m.mhz);
        }
    }
    if let Some(s) = left {
        let _ = writeln!(out, "trial {s}");
    }
    out
}

/// Displays for tests and captures. `LUMA_VIRTUAL_DISPLAYS=2` stands in for a laptop with a
/// monitor, and `display unplug` and `display plug` in the control socket move its cable.
pub struct Virtual {
    all: Vec<Connected>,
    connected: Vec<Connected>,
    layout: Vec<Part>,
    news: bool,
}
impl Virtual {
    pub fn new(size: (i32, i32)) -> Result<Self> {
        forced_scale()?;
        let mode = |size, mhz, preferred| Candidate {
            size,
            mhz,
            preferred,
            progressive: true,
        };
        let pair = std::env::var("LUMA_VIRTUAL_DISPLAYS").as_deref() == Ok("2");
        let all = if pair {
            vec![
                Connected {
                    name: "eDP-1".into(),
                    key: "eDP-1/286x179".into(),
                    label: String::new(),
                    built_in: true,
                    mm: (286, 179),
                    modes: vec![mode((2560, 1600), 60_000, true)],
                },
                Connected {
                    name: "HDMI-A-1".into(),
                    key: "HDMI-A-1/527x296".into(),
                    label: "Luma Test Monitor".into(),
                    built_in: false,
                    mm: (527, 296),
                    modes: usable(
                        [
                            mode((1920, 1080), 60_000, true),
                            mode((1920, 1080), 74_973, false),
                            mode((1920, 1080), 50_000, false),
                            mode((1680, 1050), 59_883, false),
                            mode((1600, 900), 60_000, false),
                            mode((1280, 1024), 75_025, false),
                            mode((1280, 720), 60_000, false),
                            mode((1024, 768), 60_004, false),
                        ]
                        .into_iter(),
                    ),
                },
            ]
        } else {
            vec![Connected {
                name: "Virtual-1".into(),
                key: "Virtual-1".into(),
                label: "Virtual Display".into(),
                built_in: false,
                mm: (0, 0),
                modes: usable(
                    [
                        mode(size, 75_000, true),
                        mode((1920, 1080), 75_000, false),
                        mode((1280, 800), 75_000, false),
                        mode((1024, 768), 60_000, false),
                    ]
                    .into_iter(),
                ),
            }]
        };
        Ok(Self {
            connected: all.clone(),
            layout: Saved::default().layout(&all),
            all,
            news: true,
        })
    }
    /// Stands in for moving the cable of the external display.
    fn plug(&mut self, on: bool) {
        self.connected = self.all.clone();
        self.connected.retain(|d| on || d.built_in);
        self.layout = Saved::load().layout(&self.connected);
        self.news = true;
    }
}
impl Screen for Virtual {
    fn connected(&self) -> &[Connected] {
        &self.connected
    }
    fn layout(&self) -> &[Part] {
        &self.layout
    }
    fn apply(&mut self, layout: Vec<Part>) -> Result<()> {
        self.layout = layout;
        self.news = true;
        Ok(())
    }
    fn take_news(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }
}

pub fn forced_scale() -> Result<Option<f64>> {
    let Some(text) = std::env::var("LUMA_SCALE").ok().filter(|s| s != "auto") else {
        return Ok(None);
    };
    let scale = text.parse()?;
    if !SCALES.contains(&scale) {
        return Err("unknown scale".into());
    }
    Ok(Some(scale))
}

struct Trial {
    until: Instant,
    /// The displays it was made for, and what to return to.
    keys: Vec<String>,
    before: Vec<Part>,
}
fn keys(screen: &dyn Screen) -> Vec<String> {
    screen.connected().iter().map(|d| d.key.clone()).collect()
}
/// Settings talks to this through the control socket and reads the `displays` file.
pub struct Choices {
    runtime: PathBuf,
    trial: Option<Trial>,
}
impl Choices {
    pub fn new(runtime: PathBuf) -> Self {
        Self {
            runtime,
            trial: None,
        }
    }
    pub fn wake(&self) -> Option<Instant> {
        self.trial.as_ref().map(|t| t.until)
    }
    /// Handles `display set PART;PART`, `display keep` and `display revert`.
    pub fn command(&mut self, text: &str, screen: &mut dyn Screen, app: &App) {
        let result = match text {
            "keep" => self.keep(screen),
            "revert" => {
                self.revert(screen);
                Ok(())
            }
            _ => match text.strip_prefix("set ") {
                Some(layout) => self.set(layout, screen),
                None => return,
            },
        };
        if let Err(e) = result {
            eprintln!("Displays not changed: {e}");
            notify(app, "display-failed");
        }
        self.publish(screen, app);
    }
    fn set(&mut self, text: &str, screen: &mut dyn Screen) -> Result<()> {
        let wanted = Part::list(text).ok_or("Invalid layout")?;
        for p in &wanted {
            let found = screen.connected().iter().find(|d| d.name == p.name);
            if !found.is_some_and(|d| d.supports(&p.setting)) {
                return Err("Display or mode not available".into());
            }
        }
        let layout = arrange(&wanted, screen.connected()).ok_or("Empty layout")?;
        let before = screen.layout().to_vec();
        if layout == before {
            return Ok(());
        }
        // Only another signal can leave a display without a picture.
        let signal = |p: &Part| (p.setting.size, p.setting.mhz);
        let risky = layout.iter().any(|p| {
            let old = before.iter().find(|o| o.name == p.name);
            old.is_none_or(|o| signal(o) != signal(p))
        });
        if let Err(e) = screen.apply(layout) {
            let _ = screen.apply(before);
            return Err(e);
        }
        // Trying several in a row still returns to the last one that was confirmed.
        if let Some(t) = &mut self.trial {
            t.until = Instant::now() + PATIENCE;
        } else if risky {
            self.trial = Some(Trial {
                until: Instant::now() + PATIENCE,
                keys: keys(screen),
                before,
            });
        } else {
            Saved::remember(screen.layout(), screen.connected())?;
        }
        Ok(())
    }
    fn keep(&mut self, screen: &dyn Screen) -> Result<()> {
        if self.trial.take().is_some() {
            Saved::remember(screen.layout(), screen.connected())?;
        }
        Ok(())
    }
    fn revert(&mut self, screen: &mut dyn Screen) {
        if let Some(t) = self.trial.take()
            && let Err(e) = screen.apply(t.before)
        {
            eprintln!("Previous display layout unavailable: {e}");
        }
    }
    /// Undoes an unconfirmed choice in time and tells Settings about any change.
    pub fn follow(&mut self, screen: &mut dyn Screen, app: &App) {
        // Plugging or unplugging already chose another layout.
        if self.trial.as_ref().is_some_and(|t| t.keys != keys(screen)) {
            self.trial = None;
        }
        if self.wake().is_some_and(|t| t <= Instant::now()) {
            self.revert(screen);
        }
        if screen.take_news() {
            self.publish(screen, app);
        }
    }
    fn publish(&self, screen: &dyn Screen, app: &App) {
        let left = self
            .wake()
            .map(|t| t.saturating_duration_since(Instant::now()).as_secs() + 1);
        if let Err(e) = replace_file(&self.runtime.join("displays"), &describe(screen, left)) {
            eprintln!("Display list not written: {e}");
        }
        notify(app, "displays");
    }
}
/// Virtual sessions only.
pub fn cable(text: &str, lab: &mut Virtual) -> bool {
    match text {
        "plug" => lab.plug(true),
        "unplug" => lab.plug(false),
        _ => return false,
    }
    true
}
fn notify(app: &App, message: &str) {
    let _ = app
        .sender
        .send_to(message.as_bytes(), app.runtime.join("luma-settings"));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> Vec<Connected> {
        let mode = |w, h, mhz, preferred| Candidate {
            size: (w, h),
            mhz,
            preferred,
            progressive: true,
        };
        let display = |name: &str, built_in, mm: (i32, i32), modes| Connected {
            name: name.into(),
            key: format!("{name}/{}x{}", mm.0, mm.1),
            label: String::new(),
            built_in,
            mm,
            modes,
        };
        vec![
            display("eDP-1", true, (286, 179), vec![mode(2560, 1600, 60000, true)]),
            display(
                "HDMI-A-1",
                false,
                (527, 296),
                vec![
                    mode(1920, 1080, 75000, false),
                    mode(1920, 1080, 60000, true),
                    mode(1280, 720, 60000, false),
                ],
            ),
        ]
    }
    fn places(layout: &[Part]) -> Vec<(&str, Role, (i32, i32))> {
        layout.iter().map(|p| (&p.name[..], p.role, p.at)).collect()
    }
    fn layout(text: &str) -> Vec<Part> {
        arrange(&Part::list(text).unwrap(), &pair()).unwrap()
    }
    #[test]
    fn layouts_survive_a_round_trip() {
        let text = "HDMI-A-1 main 0,0 1920x1080@59940 auto;eDP-1 mirror -5,7 2560x1600@60000 1.25";
        assert_eq!(join(&Part::list(text).unwrap()), text);
        for bad in [
            "",
            "HDMI-A-1 main 0,0 1920x1080@60000",
            "HDMI-A-1 main 0 1920x1080@60000 1",
            "HDMI-A-1 first 0,0 1920x1080@60000 1",
            "HDMI-A-1 main 0,0 0x1080@60000 1",
            "HDMI-A-1 main 0,0 800x600@0 1",
            "HDMI-A-1 main 0,0 800x600@60000 3",
        ] {
            assert_eq!(Part::list(bad), None, "{bad}");
        }
    }
    #[test]
    fn a_new_monitor_becomes_the_main_display_and_extends_the_laptop() {
        let found = Saved::default().layout(&pair());
        assert_eq!(
            places(&found),
            [
                ("HDMI-A-1", Role::Main, (0, 0)),
                ("eDP-1", Role::Extended, (-1280, 0))
            ]
        );
        assert_eq!(found[0].setting.mhz, 60000);
        let alone = Saved::default().layout(&pair()[..1]);
        assert_eq!(places(&alone), [("eDP-1", Role::Main, (0, 0))]);
        assert!(Saved::default().layout(&[]).is_empty());
    }
    #[test]
    fn displays_touch_without_overlapping() {
        // Dropped on top of the main display, then far away from it.
        let edp = "eDP-1 extended";
        let main = "HDMI-A-1 main 0,0 1920x1080@60000 1";
        let at = |x: i32, y: i32| {
            layout(&format!("{main};{edp} {x},{y} 2560x1600@60000 2"))[1].at
        };
        assert_eq!(at(1800, 100), (1920, 100));
        assert_eq!(at(-9000, 0), (-1280, 0));
        assert_eq!(at(300, 1000), (300, 1080));
        // A corner would trap the pointer, so some of the edge is always shared.
        assert_eq!(at(1920, 1080).1, 1080 - 200);
        // The main display defines the origin.
        let moved = layout(
            "HDMI-A-1 extended 1280,0 1920x1080@60000 1;eDP-1 main 100,50 2560x1600@60000 2",
        );
        assert_eq!(
            places(&moved),
            [
                ("eDP-1", Role::Main, (0, 0)),
                ("HDMI-A-1", Role::Extended, (1280, -50))
            ]
        );
    }
    #[test]
    fn a_layout_always_has_one_main_display() {
        let mirrored = layout(
            "eDP-1 mirror 0,0 2560x1600@60000 2;HDMI-A-1 mirror 9,9 1920x1080@60000 1",
        );
        assert_eq!(
            places(&mirrored),
            [
                ("eDP-1", Role::Main, (0, 0)),
                ("HDMI-A-1", Role::Mirror, (0, 0))
            ]
        );
        let gone = layout("DP-9 main 0,0 800x600@60000 1;eDP-1 extended 5,5 2560x1600@60000 2");
        assert_eq!(places(&gone), [("eDP-1", Role::Main, (0, 0))]);
    }
    #[test]
    fn each_combination_keeps_its_own_layout() {
        let mut saved = Saved::parse("broken\neDP-1/286x179 main 0,0 2560x1600@60000 1.5\n");
        assert_eq!(saved.layout(&pair()[..1])[0].setting.scale, Some(1.5));
        // The laptop keeps its scale next to a monitor that was never arranged.
        assert_eq!(saved.layout(&pair())[1].setting.scale, Some(1.5));
        let both = "eDP-1/286x179 main 0,0 2560x1600@60000 2;\
                    HDMI-A-1/527x296 mirror 0,0 1280x720@60000 auto";
        saved.set(Part::list(both).unwrap());
        saved.set(Part::list(both).unwrap());
        assert_eq!(saved.0.len(), 2);
        assert_eq!(Saved::parse(&saved.text()).text(), saved.text());
        let found = saved.layout(&pair());
        assert_eq!(found[1].role, Role::Mirror);
        assert_eq!(found[1].setting.size, (1280, 720));
    }
    #[test]
    fn offers_leave_out_what_cannot_be_used() {
        let mode = |w, h, mhz, preferred, progressive| Candidate {
            size: (w, h),
            mhz,
            preferred,
            progressive,
        };
        let list = usable(
            [
                mode(1280, 720, 60000, false, true),
                mode(1920, 1080, 60000, false, true),
                mode(1920, 1080, 60000, true, true),
                mode(1920, 1080, 30000, false, false),
                mode(640, 480, 60000, false, true),
            ]
            .into_iter(),
        );
        let sizes: Vec<_> = list.iter().map(|m| (m.size.0, m.preferred)).collect();
        assert_eq!(sizes, [(1920, true), (1280, false)]);
    }
    #[test]
    fn monitors_say_their_name() {
        let mut edid = [0u8; 128];
        edid[72..77].copy_from_slice(&[0, 0, 0, 0xfc, 0]);
        edid[77..90].copy_from_slice(b"LG ULTRA\n    ");
        assert_eq!(product(&edid).as_deref(), Some("LG ULTRA"));
        assert_eq!(product(&edid[..100]), None);
        assert_eq!(product(&[0; 128]), None);
    }
    #[test]
    fn an_unconfirmed_mode_goes_back_to_the_confirmed_one() {
        let mut screen = Virtual::new((1280, 800)).unwrap();
        let mut choices = Choices::new(PathBuf::new());
        let set = |c: &mut Choices, s: &mut Virtual, mode: &str| {
            c.set(&format!("Virtual-1 main 0,0 {mode} auto"), s)
        };
        set(&mut choices, &mut screen, "1920x1080@75000").unwrap();
        set(&mut choices, &mut screen, "1024x768@60000").unwrap();
        assert_eq!(screen.layout()[0].setting.size, (1024, 768));
        assert!(set(&mut choices, &mut screen, "1111x999@75000").is_err());
        choices.revert(&mut screen);
        assert_eq!(screen.layout()[0].setting.size, (1280, 800));
        assert!(choices.wake().is_none());
    }
}
