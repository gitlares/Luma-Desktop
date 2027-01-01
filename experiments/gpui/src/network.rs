//! Optional NetworkManager adapter. Settings connects only after explicit user confirmation.
use super::*;
macro_rules! wifi {
    ($outer:literal, $middle:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.9"><path d="M1.9 9.5Q12-.3 22.1 9.5" opacity=""#,
            $outer,
            r#""/><path d="M5.7 13.6Q12 7.6 18.3 13.6" opacity=""#,
            $middle,
            r#""/><path d="M12 20.6 8.4 16.7Q12 13.5 15.6 16.7Z" fill="black" stroke="none"/></svg>"#
        )
        .as_bytes()
    };
}
pub const WIFI: &[u8] = wifi!("1", "1");
const WIFI_FAIR: &[u8] = wifi!(".3", "1");
const WIFI_WEAK: &[u8] = wifi!(".3", ".3");
pub const LOCK:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="5" y="10.5" width="14" height="10.5" rx="2.4"/><path d="M8 11V7.5a4 4 0 0 1 8 0V11" fill="none" stroke="black" stroke-width="2"/></svg>"#;
/// The bars a person sees, not the exact percentage.
pub fn bars(strength: u8) -> &'static [u8] {
    match strength {
        0..=34 => WIFI_WEAK,
        35..=64 => WIFI_FAIR,
        _ => WIFI,
    }
}
pub const OFFLINE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><path d="M2 8Q12 0 22 8M6 12Q12 7 18 12M9 16Q12 13.4 15 16M3 3L21 21"/></svg>"#;
pub const WIRED:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2"><rect x="2" y="5" width="20" height="13" rx="3"/><path d="M7 5v5m5-5v5m5-5v5"/></svg>"#;
#[derive(Clone, Default, PartialEq)]
pub enum Network {
    #[default]
    Unknown,
    Offline,
    Wired,
    Wifi(String, Option<u8>),
}
fn query(args: &[&str]) -> Option<String> {
    let out = Command::new("nmcli")
        .env("LC_ALL", "C.UTF-8")
        .args([
            "--wait",
            "7",
            "--terse",
            "--escape",
            if args[0].contains("DEVICE") {
                "yes"
            } else {
                "no"
            },
            "--fields",
        ])
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
impl Network {
    pub fn read() -> Self {
        let Some(rows) = query(&["TYPE,STATE", "device", "status"]) else {
            return Self::Unknown;
        };
        if rows.lines().any(|s| s == "wifi:connected") {
            let rows = query(&[
                "IN-USE,SIGNAL,SSID",
                "device",
                "wifi",
                "list",
                "--rescan",
                "no",
            ])
            .unwrap_or_default();
            return Self::wifi(&rows);
        }
        if rows.lines().any(|s| s == "ethernet:connected") {
            Self::Wired
        } else {
            Self::Offline
        }
    }
    fn wifi(rows: &str) -> Self {
        let current = rows
            .lines()
            .find_map(|s| s.strip_prefix("*:")?.split_once(':'));
        if let Some((signal, name)) = current {
            Self::Wifi(
                name.chars().filter(|c| !c.is_control()).take(32).collect(),
                signal.parse().ok().filter(|v| *v <= 100),
            )
        } else {
            Self::Wifi(String::new(), None)
        }
    }
    pub fn symbol(&self) -> &'static [u8] {
        match self {
            Self::Wifi(_, strength) => bars(strength.unwrap_or(100)),
            Self::Wired => WIRED,
            _ => OFFLINE,
        }
    }
}
#[::core::prelude::v1::test]
fn active_network_only() {
    assert!(
        matches!(Network::wifi(":91:other\n*:72:test:lab"),Network::Wifi(n,Some(72)) if n=="test:lab")
    );
    assert!(matches!(Network::wifi(":80:other"),Network::Wifi(n,None) if n.is_empty()));
}

// Settings owns network details only while the application is open.
#[derive(Clone, PartialEq, Debug)]
pub enum Auth {
    Open,
    Personal,
    Unsupported,
    Wired,
}
#[derive(Clone, Debug)]
pub struct Choice {
    pub name: String,
    pub device: String,
    pub auth: Auth,
    pub active: bool,
    pub available: bool,
    pub strength: u8,
    pub security: String,
    /// A saved profile carries this network's name.
    pub known: bool,
    bssid: String,
}
#[derive(Default)]
pub struct Snapshot {
    pub choices: Vec<Choice>,
    /// Whether Wi-Fi is on. None without a Wi-Fi adapter.
    pub radio: Option<bool>,
    pub error: bool,
}

fn fields(line: &str) -> Vec<String> {
    let mut result = vec![];
    let mut value = String::new();
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                if let Some(c) = chars.next() {
                    value.push(c)
                }
            }
            ':' => result.push(std::mem::take(&mut value)),
            _ => value.push(ch),
        }
    }
    result.push(value);
    result
}
fn wifi(line: &str) -> Option<Choice> {
    let f = fields(line);
    let [connected, signal, security, bssid, device, name] = f.as_slice() else {
        return None;
    };
    if name.is_empty()
        || name.chars().any(char::is_control)
        || device.is_empty()
        || bssid.len() != 17
        || !bssid
            .split(':')
            .all(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return None;
    }
    let auth = if security.is_empty() || security == "--" {
        Auth::Open
    } else if security
        .split_whitespace()
        .all(|s| matches!(s, "WPA1" | "WPA2" | "WPA3"))
    {
        Auth::Personal
    } else {
        Auth::Unsupported
    };
    Some(Choice {
        name: name.clone(),
        device: device.clone(),
        auth,
        active: connected == "*",
        available: true,
        strength: signal.parse::<u8>().ok()?.min(100),
        security: security.clone(),
        known: false,
        bssid: bssid.clone(),
    })
}
impl Snapshot {
    pub fn read(scan: bool) -> Self {
        let mut result = Self::default();
        let Some(devices) = query(&["TYPE,STATE,DEVICE", "device", "status"]) else {
            return Self {
                error: true,
                ..Default::default()
            };
        };
        let mut radio = false;
        for line in devices.lines() {
            let values = fields(line);
            let [kind, state, device] = values.as_slice() else {
                continue;
            };
            if kind == "wifi" {
                radio = true;
            }
            if kind == "ethernet" && !device.is_empty() {
                result.choices.push(Choice {
                    name: format!("Ethernet · {device}"),
                    device: device.clone(),
                    auth: Auth::Wired,
                    active: state.starts_with("connected"),
                    available: state == "disconnected",
                    strength: 0,
                    security: String::new(),
                    known: false,
                    bssid: String::new(),
                });
            }
        }
        if radio {
            result.radio = query(&["WIFI", "radio"]).map(|s| s.trim() == "enabled");
            if let Some(rows) = query(&[
                "IN-USE,SIGNAL,SECURITY,BSSID,DEVICE,SSID",
                "device",
                "wifi",
                "list",
                "--rescan",
                if scan { "yes" } else { "no" },
            ]) {
                result.add_wifi(&rows);
                result.mark_known(&query(&["TYPE,NAME", "connection", "show"]).unwrap_or_default());
            } else {
                result.error = true
            }
        }
        result
    }
    fn mark_known(&mut self, rows: &str) {
        let saved: std::collections::HashSet<_> = rows
            .lines()
            .filter_map(|s| s.strip_prefix("802-11-wireless:"))
            .collect();
        for c in &mut self.choices {
            c.known = c.auth != Auth::Wired && saved.contains(c.name.as_str());
        }
    }
    fn add_wifi(&mut self, rows: &str) {
        let mut aps: Vec<_> = rows.lines().filter_map(wifi).collect();
        aps.sort_by_key(|r| std::cmp::Reverse((r.active, r.strength)));
        let mut seen = std::collections::HashSet::new();
        self.choices.extend(
            aps.into_iter()
                .filter(|r| seen.insert((r.name.clone(), r.security.clone()))),
        )
    }
}
/// Turn the Wi-Fi radio on or off. Physical sessions only.
pub fn set_radio(on: bool) -> bool {
    std::env::var_os("LUMA_DIRECT").is_some()
        && Command::new("nmcli")
            .args(["radio", "wifi", if on { "on" } else { "off" }])
            .status()
            .is_ok_and(|s| s.success())
}

// The menu hands a network that needs a password to System Settings, which has a keyboard.
fn request_file() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| std::path::PathBuf::from(d).join("join-network"))
}
impl Snapshot {
    /// Take the network chosen in the menu, once.
    pub fn take_request(&self) -> Option<Choice> {
        let path = request_file()?;
        let bssid = std::fs::read_to_string(&path).ok()?;
        let _ = std::fs::remove_file(path);
        self.choices
            .iter()
            .find(|c| c.bssid == bssid && c.can_join())
            .cloned()
    }
}
impl Choice {
    pub fn request(&self) {
        if let Some(path) = request_file() {
            let _ = std::fs::write(path, &self.bssid);
        }
    }
    /// Joining needs no password from the user.
    pub fn is_direct(&self) -> bool {
        self.can_join() && (self.known || self.auth == Auth::Open)
    }
    pub fn can_join(&self) -> bool {
        self.available && !self.active && self.auth != Auth::Unsupported
    }
    fn args(&self) -> Vec<&str> {
        if self.auth == Auth::Wired {
            vec!["device", "connect", &self.device]
        } else {
            vec![
                "device",
                "wifi",
                "connect",
                &self.bssid,
                "ifname",
                &self.device,
            ]
        }
    }
    pub fn connect(&self, password: &str) -> bool {
        use std::{io::Write, process::Stdio};
        if !self.can_join()
            || std::env::var_os("LUMA_DIRECT").is_none()
            || password.chars().any(char::is_control)
        {
            return false;
        }
        let mut cmd = Command::new("nmcli");
        cmd.env("LC_ALL", "C.UTF-8")
            .args(["--wait", "20", "--colors", "no"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .stdin(Stdio::null());
        let ask = self.auth == Auth::Personal && !password.is_empty();
        if ask {
            cmd.arg("--ask").stdin(Stdio::piped());
        }
        let Ok(mut child) = cmd.args(self.args()).spawn() else {
            return false;
        };
        if let Some(mut input) = child.stdin.take() {
            // NetworkManager can use a saved profile without prompting.
            let _ = writeln!(input, "{password}");
        }
        child.wait().is_ok_and(|status| status.success())
    }
}

#[::core::prelude::v1::test]
fn wifi_identity_and_security() {
    let mut snapshot = Snapshot::default();
    snapshot.add_wifi(
        r":95:WPA2:11\:22\:33\:44\:55\:66:wlan0:Lab\:2\\a
*:50:WPA2:11\:22\:33\:44\:55\:67:wlan0:Lab\:2\\a
:63:WPA2 802.1X:11\:22\:33\:44\:55\:68:wlan0:Office
:45::11\:22\:33\:44\:55\:69:wlan0:--other
:36:WPA2:11\:22\:33\:44\:55\:70:wlan0:",
    );
    assert_eq!(snapshot.choices.len(), 3);
    snapshot.mark_known("802-11-wireless:Lab:2\\a\n802-3-ethernet:Office\nvpn:--other");
    assert_eq!(
        snapshot.choices.iter().map(|c| c.known).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert!(snapshot.choices[2].is_direct() && !snapshot.choices[1].is_direct());
    let active = &snapshot.choices[0];
    assert!(active.active && !active.can_join());
    assert_eq!(active.name, r"Lab:2\a");
    assert!(!snapshot.choices[1].can_join());
    assert_eq!(snapshot.choices[2].auth, Auth::Open);
    assert_eq!(
        snapshot.choices[2].args(),
        [
            "device",
            "wifi",
            "connect",
            "11:22:33:44:55:69",
            "ifname",
            "wlan0"
        ]
    );
}

// Run the connection path in a child so the test runner's environment is untouched.
#[::core::prelude::v1::test]
fn password_uses_private_stdin() {
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../compositor/measurements/network");
    if std::env::var_os("LUMA_TEST_NETWORK").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "network::password_uses_private_stdin"])
            .env_clear()
            .env("PATH", &fixture)
            .env("LUMA_TEST_NETWORK", "1")
            .env("LUMA_DIRECT", "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    assert_eq!(std::env::var_os("PATH").unwrap(), fixture.as_os_str());
    let target = wifi(r":86:WPA3:11\:22\:33\:44\:55\:67:wlan0:Workshop").unwrap();
    assert!(target.connect("fixture value"));
    assert!(!target.connect("fixture\nvalue"));
}
