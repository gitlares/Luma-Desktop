//! Per-tab presets. Only the preferred preset is written to disk.
use std::{fs, io, path::PathBuf};
use wezterm_term::{
    TerminalConfiguration,
    color::{ColorPalette, SrgbaTuple},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    #[default]
    Midnight,
    Paper,
    Ocean,
}
impl Profile {
    pub const ALL: [Self; 3] = [Self::Midnight, Self::Paper, Self::Ocean];
    pub fn name(self, es: bool) -> &'static str {
        match (self, es) {
            (Self::Midnight, false) => "Midnight",
            (Self::Midnight, true) => "Medianoche",
            (Self::Paper, false) => "Paper",
            (Self::Paper, true) => "Papel",
            (Self::Ocean, false) => "Ocean",
            (Self::Ocean, true) => "Océano",
        }
    }
    pub fn background(self) -> u32 {
        match self {
            Self::Midnight => 0x171a21,
            Self::Paper => 0xfffdf7,
            Self::Ocean => 0x072738,
        }
    }
    pub fn cursor(self) -> u32 {
        if self == Self::Paper {
            0x16395e
        } else {
            0xfff5cf
        }
    }
    fn path() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .map(|p| p.join(".config"))
            })
            .map(|p| p.join("luma-terminal/profile"))
    }
    fn parse(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|p| p.name(false) == s.trim())
            .unwrap_or_default()
    }
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .map_or_else(Self::default, |s| Self::parse(&s))
    }
    pub fn save(self) -> io::Result<()> {
        let path = Self::path().ok_or_else(|| io::Error::other("No configuration directory"))?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(std::process::id().to_string());
        use io::Write;
        let mut f = fs::File::create_new(&tmp)?;
        let result = writeln!(f, "{}", self.name(false)).and_then(|_| fs::rename(&tmp, &path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
impl TerminalConfiguration for Profile {
    fn color_palette(&self) -> ColorPalette {
        let mut palette = ColorPalette::default();
        (palette.foreground, palette.background) = match self {
            Self::Midnight => (
                SrgbaTuple(0.92, 0.93, 0.96, 1.),
                SrgbaTuple(0.09, 0.10, 0.13, 1.),
            ),
            Self::Paper => (
                SrgbaTuple(0.12, 0.14, 0.2, 1.),
                SrgbaTuple(1., 0.992, 0.969, 1.),
            ),
            Self::Ocean => (
                SrgbaTuple(0.81, 0.96, 0.98, 1.),
                SrgbaTuple(0.027, 0.153, 0.22, 1.),
            ),
        };
        palette
    }
    fn scrollback_size(&self) -> usize {
        2000
    }
}
#[test]
fn profile_keys_are_stable() {
    for p in Profile::ALL {
        assert_eq!(Profile::parse(p.name(false)), p);
        assert!(!p.name(true).is_empty());
    }
    assert_eq!(Profile::parse("broken"), Profile::Midnight);
}
