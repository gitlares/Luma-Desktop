//! Optional NetworkManager adapter. No daemon, scanning, saved secrets or network mutations.
use super::*;
pub const WIFI:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.4" stroke-linecap="round"><path d="M2 8Q12 0 22 8M5.5 12Q12 6.5 18.5 12M9 16Q12 13.4 15 16"/><circle cx="12" cy="19" r=".95" fill="black"/></svg>"#;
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
        .env("LC_ALL", "C")
        .args(["--wait", "2", "--terse", "--escape", "no", "--fields"])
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
            Self::Wifi(..) => WIFI,
            Self::Wired => WIRED,
            _ => OFFLINE,
        }
    }
    pub fn title(&self) -> &'static str {
        match self {
            Self::Wifi(..) => "Wi-Fi",
            Self::Wired => "Ethernet",
            _ => &ui().network,
        }
    }
    pub fn details(&self) -> String {
        match self {
            Self::Wifi(name, strength) => {
                let mut text = if name.is_empty() {
                    ui().connected.clone()
                } else {
                    name.clone()
                };
                if let Some(n) = strength {
                    text.push_str(&format!("  ·  {n}%"));
                }
                text
            }
            Self::Wired => ui().connected.clone(),
            Self::Offline => ui().offline.clone(),
            Self::Unknown => ui().unknown.clone(),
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
