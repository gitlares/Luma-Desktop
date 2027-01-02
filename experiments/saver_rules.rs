//! Shared by Settings and the compositor. Missing or invalid preferences never enable animation.
use std::{fs, io, path::PathBuf};

pub const MINUTES: [u32; 6] = [1, 2, 3, 5, 10, 15];
pub const LEVELS: [u32; 5] = [50, 75, 100, 125, 150];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaverRules {
    pub enabled: bool,
    pub minutes: u32,
    pub speed: u32,
    pub intensity: u32,
    pub abstract_flow: bool,
    pub battery: bool,
}
impl Default for SaverRules {
    fn default() -> Self {
        Self {
            enabled: false,
            minutes: 1,
            speed: 100,
            intensity: 100,
            abstract_flow: true,
            battery: false,
        }
    }
}
impl SaverRules {
    fn path() -> io::Result<PathBuf> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .ok_or(io::ErrorKind::NotFound)?;
        Ok(config.join("luma/screen-saver"))
    }
    fn parse(text: &str) -> Option<Self> {
        let mut fields = text.split_whitespace();
        if fields.next()? != "v1" {
            return None;
        }
        let prefs = Self {
            enabled: fields.next()?.parse().ok()?,
            minutes: fields.next()?.parse().ok()?,
            speed: fields.next()?.parse().ok()?,
            intensity: fields.next()?.parse().ok()?,
            abstract_flow: fields.next()?.parse().ok()?,
            battery: fields.next()?.parse().ok()?,
        };
        (fields.next().is_none()
            && MINUTES.contains(&prefs.minutes)
            && LEVELS.contains(&prefs.speed)
            && LEVELS.contains(&prefs.intensity))
        .then_some(prefs)
    }
    pub fn load() -> Self {
        Self::path()
            .ok()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| Self::parse(&s))
            .unwrap_or_default()
    }
    fn describe(&self) -> String {
        format!(
            "v1 {} {} {} {} {} {}\n",
            self.enabled,
            self.minutes,
            self.speed,
            self.intensity,
            self.abstract_flow,
            self.battery
        )
    }
    #[allow(dead_code)]
    pub fn save(&self) -> io::Result<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, self.describe())?;
        fs::rename(tmp, path)
    }
    #[allow(dead_code)]
    pub fn reduced() -> bool {
        Self::path()
            .ok()
            .and_then(|p| fs::read_to_string(p.with_file_name("settings.toml")).ok())
            .is_some_and(|s| {
                s.lines().any(|l| {
                    l.split_once('=')
                        .is_some_and(|(k, v)| k.trim() == "reduce_motion" && v.trim() == "true")
                })
            })
    }
}
#[test]
fn validated_saver_preferences() {
    let prefs = SaverRules {
        enabled: true,
        speed: 75,
        ..Default::default()
    };
    assert_eq!(SaverRules::parse(&prefs.describe()), Some(prefs));
    for bad in [
        "v1 true 0 75 100 true false",
        "v1 true 1 999 100 true false",
        "v1 true 1 100 100 true",
        "",
    ] {
        assert_eq!(SaverRules::parse(bad), None)
    }
}
