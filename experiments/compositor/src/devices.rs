//! Trackpad and mouse preferences, starting like macOS. Settings changes them through the
//! control socket and reads the `input` file. Applied to physical devices by the monitor.
use super::*;
use std::{fs, path::Path};

/// Scrolling speed steps, applied by the compositor because libinput has no such option.
const SCROLL: [f64; 7] = [0.25, 0.5, 0.75, 1., 1.5, 2., 3.];
/// Tracking speed steps on each side of the libinput default.
const SPEED: i8 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub trackpad_speed: i8,
    pub mouse_speed: i8,
    /// One switch for both, linked as in macOS.
    pub natural: bool,
    pub tap: bool,
    /// Secondary click in the bottom right corner instead of with two fingers.
    pub corner: bool,
    /// The left button of a mouse makes the secondary click.
    pub left_secondary: bool,
    pub trackpad_scroll: u8,
    pub mouse_scroll: u8,
    pub zoom: bool,
    pub rotate: bool,
    /// Fingers that move between desktops, or 0.
    pub swipe: u8,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            trackpad_speed: 0,
            mouse_speed: 0,
            natural: true,
            tap: false,
            corner: false,
            left_secondary: false,
            trackpad_scroll: 3,
            mouse_scroll: 3,
            zoom: true,
            rotate: true,
            swipe: 3,
        }
    }
}
impl Config {
    /// Returns whether the pair was understood. Anything else changes nothing.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let choice = |a: &str, b: &str| match value {
            v if v == a => Some(false),
            v if v == b => Some(true),
            _ => None,
        };
        let flag = || choice("0", "1");
        let speed = || value.parse().ok().filter(|n: &i8| n.abs() <= SPEED);
        let step = || value.parse().ok().filter(|n| usize::from(*n) < SCROLL.len());
        fn put<T>(slot: &mut T, value: Option<T>) -> bool {
            value.map(|v| *slot = v).is_some()
        }
        match key {
            "trackpad-speed" => put(&mut self.trackpad_speed, speed()),
            "mouse-speed" => put(&mut self.mouse_speed, speed()),
            "natural-scroll" => put(&mut self.natural, flag()),
            "tap-to-click" => put(&mut self.tap, flag()),
            "secondary-click" => put(&mut self.corner, choice("two-fingers", "bottom-right")),
            "mouse-secondary" => put(&mut self.left_secondary, choice("right", "left")),
            "trackpad-scroll" => put(&mut self.trackpad_scroll, step()),
            "mouse-scroll" => put(&mut self.mouse_scroll, step()),
            "zoom" => put(&mut self.zoom, flag()),
            "rotate" => put(&mut self.rotate, flag()),
            "swipe-desktops" => put(
                &mut self.swipe,
                match value {
                    "off" => Some(0),
                    "3" => Some(3),
                    "4" => Some(4),
                    _ => None,
                },
            ),
            _ => false,
        }
    }
    fn parse(text: &str) -> Self {
        let mut config = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once(' ')) {
            config.set(key, value);
        }
        config
    }
    fn describe(&self) -> String {
        let flag = u8::from;
        let swipe = match self.swipe {
            0 => "off".into(),
            n => n.to_string(),
        };
        format!(
            "trackpad-speed {}\nmouse-speed {}\nnatural-scroll {}\ntap-to-click {}\n\
             secondary-click {}\nmouse-secondary {}\ntrackpad-scroll {}\nmouse-scroll {}\n\
             zoom {}\nrotate {}\nswipe-desktops {swipe}\n",
            self.trackpad_speed,
            self.mouse_speed,
            flag(self.natural),
            flag(self.tap),
            if self.corner { "bottom-right" } else { "two-fingers" },
            if self.left_secondary { "left" } else { "right" },
            self.trackpad_scroll,
            self.mouse_scroll,
            flag(self.zoom),
            flag(self.rotate),
        )
    }
    pub fn scroll_factor(&self, finger: bool) -> f64 {
        let step = if finger {
            self.trackpad_scroll
        } else {
            self.mouse_scroll
        };
        SCROLL[usize::from(step)]
    }
}

#[derive(Default)]
pub struct Pointing {
    pub config: Config,
    /// None keeps the choices in memory, for tests.
    saved: Option<PathBuf>,
    pub trackpad: bool,
    pub mouse: bool,
    /// Devices need the configuration or Settings needs the list again.
    pub changed: bool,
}
impl Pointing {
    pub fn load() -> Self {
        let home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
        let saved = home.map(|h| h.join("luma/input"));
        let config = saved.as_deref().and_then(|p| fs::read_to_string(p).ok());
        // Virtual sessions have no devices. Tests name the ones they pretend to have.
        let pretend = std::env::var("LUMA_VIRTUAL_INPUT").unwrap_or_default();
        Self {
            config: config.map_or_else(Config::default, |t| Config::parse(&t)),
            saved,
            trackpad: pretend.contains("trackpad"),
            mouse: pretend.contains("mouse"),
            changed: true,
        }
    }
    /// Handles `input KEY VALUE` from the control socket.
    pub fn command(&mut self, text: &str) {
        let Some((key, value)) = text.split_once(' ') else {
            return;
        };
        let before = self.config;
        if !self.config.set(key, value) || self.config == before {
            return;
        }
        self.changed = true;
        if let Some(path) = &self.saved {
            let written = path
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| outputs::replace_file(path, &self.config.describe()));
            if let Err(e) = written {
                eprintln!("Input preferences not saved: {e}");
            }
        }
    }
    fn describe(&self) -> String {
        let mut text = String::from("devices");
        for (there, name) in [(self.trackpad, " trackpad"), (self.mouse, " mouse")] {
            if there {
                text.push_str(name);
            }
        }
        text.push('\n');
        text + &self.config.describe()
    }
    pub fn publish(&self, runtime: &Path) -> std::io::Result<()> {
        outputs::replace_file(&runtime.join("input"), &self.describe())
    }
}

#[cfg(feature = "monitor")]
pub fn is_trackpad(device: &::input::Device) -> bool {
    device.config_tap_finger_count() > 0
}
#[cfg(feature = "monitor")]
pub fn is_mouse(device: &::input::Device) -> bool {
    device.has_capability(::input::DeviceCapability::Pointer)
        && device.config_accel_is_available()
        && !is_trackpad(device)
}
/// Options a device does not have are left alone.
#[cfg(feature = "monitor")]
pub fn apply(config: &Config, device: &mut ::input::Device) {
    use ::input::{ClickMethod, ScrollMethod, TapButtonMap};
    let trackpad = is_trackpad(device);
    if !trackpad && !is_mouse(device) {
        return;
    }
    let speed = if trackpad {
        config.trackpad_speed
    } else {
        config.mouse_speed
    };
    let mut results = vec![];
    if device.config_accel_is_available() {
        results.push(("speed", device.config_accel_set_speed(f64::from(speed) / f64::from(SPEED))));
    }
    if device.config_scroll_has_natural_scroll() {
        let natural = device.config_scroll_set_natural_scroll_enabled(config.natural);
        results.push(("natural scrolling", natural));
    }
    if trackpad {
        if device.config_scroll_methods().contains(&ScrollMethod::TwoFinger) {
            results.push(("two-finger scrolling", device.config_scroll_set_method(ScrollMethod::TwoFinger)));
        }
        results.push(("tap button map", device.config_tap_set_button_map(TapButtonMap::LeftRightMiddle)));
        results.push(("tap to click", device.config_tap_set_enabled(config.tap)));
        let method = if config.corner {
            ClickMethod::ButtonAreas
        } else {
            ClickMethod::Clickfinger
        };
        if device.config_click_methods().contains(&method) {
            results.push(("secondary click", device.config_click_set_method(method)));
        }
    } else if device.config_left_handed_is_available() {
        results.push(("mouse buttons", device.config_left_handed_set(config.left_secondary)));
    }
    for (what, result) in results {
        if let Err(e) = result {
            eprintln!("{}: {what} not set: {e:?}", device.name());
        }
    }
}

#[test]
fn the_start_is_like_macos_and_survives_a_round_trip() {
    let mut config = Config::default();
    assert!(config.natural && !config.tap && !config.corner && !config.left_secondary);
    assert_eq!(config.swipe, 3);
    for (key, value) in [
        ("trackpad-speed", "-5"),
        ("natural-scroll", "0"),
        ("tap-to-click", "1"),
        ("secondary-click", "bottom-right"),
        ("mouse-secondary", "left"),
        ("mouse-scroll", "6"),
        ("swipe-desktops", "off"),
    ] {
        assert!(config.set(key, value), "{key}");
    }
    assert_eq!(Config::parse(&config.describe()), config);
    assert_eq!(config.scroll_factor(false), 3.);
}
#[test]
fn nonsense_changes_nothing() {
    let mut config = Config::default();
    for (key, value) in [
        ("trackpad-speed", "9"),
        ("trackpad-scroll", "7"),
        ("natural-scroll", "yes"),
        ("swipe-desktops", "2"),
        ("unknown", "1"),
    ] {
        assert!(!config.set(key, value), "{key}");
    }
    assert_eq!(config, Config::default());
}
