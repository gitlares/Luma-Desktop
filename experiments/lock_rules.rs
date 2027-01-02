//! Choices of Settings, Lock Screen. Settings writes the file and the compositor applies it.
use std::{fs, io, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    /// Minutes without input before the displays turn off. Zero means never.
    pub battery: u32,
    pub adapter: u32,
    /// Seconds after that before a password is needed, or none to never ask.
    pub password: Option<u32>,
    /// Shown on the lock screen, for example to return a lost computer.
    pub message: String,
}
impl Default for Rules {
    /// Same as macOS on a portable.
    fn default() -> Self {
        Self {
            battery: 2,
            adapter: 10,
            password: Some(5),
            message: String::new(),
        }
    }
}
impl Rules {
    fn path() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|h| h.join("luma/lock-screen"))
    }
    pub fn load() -> Self {
        let text = Self::path().and_then(|p| fs::read_to_string(p).ok());
        text.map_or_else(Self::default, |t| Self::parse(&t))
    }
    fn parse(text: &str) -> Self {
        let mut rules = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once(' ')) {
            let number = value.parse::<u32>().ok().filter(|n| *n <= 86_400);
            match (key, number) {
                ("battery", Some(n)) => rules.battery = n,
                ("adapter", Some(n)) => rules.adapter = n,
                ("password", n) if n.is_some() || value == "never" => rules.password = n,
                ("message", _) => rules.message = tidy(value),
                _ => (),
            }
        }
        rules
    }
    fn describe(&self) -> String {
        let password = self.password.map_or("never".into(), |n| n.to_string());
        format!(
            "battery {}\nadapter {}\npassword {password}\nmessage {}\n",
            self.battery,
            self.adapter,
            tidy(&self.message)
        )
    }
    #[allow(dead_code)]
    pub fn save(&self) -> io::Result<()> {
        let path = Self::path().ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(path.parent().unwrap())?;
        let new = path.with_extension("new");
        fs::write(&new, self.describe())?;
        fs::rename(new, path)
    }
}
/// One line that fits on the screen.
fn tidy(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(120).collect()
}

#[test]
fn rules_survive_the_file_and_ignore_nonsense() {
    let rules = Rules {
        battery: 0,
        adapter: 180,
        password: None,
        message: "Call 555 <3".into(),
    };
    assert_eq!(Rules::parse(&rules.describe()), rules);
    assert_eq!(Rules::parse("battery x\npassword soon\nadapter -1\n\nz"), Rules::default());
}
