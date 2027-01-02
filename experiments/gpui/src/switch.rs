//! Changing between people without closing anything. The session left behind is locked first.
use super::*;
use accounts::Account;
use sessions::Session;
use std::process::Stdio;

const UNIT: &str = "/usr/lib/systemd/system/luma-switch@.service";
/// Accounts below this number belong to the system, such as the one of the login screen.
const PEOPLE: u32 = 1000;

pub fn available() -> bool {
    std::env::var_os("LUMA_DIRECT").is_some() && std::path::Path::new(UNIT).exists()
}
#[derive(Debug, PartialEq)]
enum Way {
    /// Someone's session, or a login screen that is already waiting.
    Console(i32),
    /// A free console for another login screen.
    New(i32),
}
/// Where to go for an account, or for the login screen without one.
fn way(all: &[Session], uid: Option<u32>) -> Option<Way> {
    let wanted = |s: &&Session| uid.map_or(s.uid < PEOPLE, |u| s.uid == u);
    let waiting = || all.iter().find(|s| s.uid < PEOPLE);
    if let Some(s) = all.iter().find(wanted).or_else(waiting) {
        return Some(Way::Console(s.console));
    }
    sessions::MORE
        .into_iter()
        .find(|&n| all.iter().all(|s| s.console != n))
        .map(Way::New)
}
/// The compositor locks before it leaves the console.
pub fn console(n: i32) {
    window_command(&format!("console {n}"), "");
}
/// Blocks for a moment. Call from a background task.
pub fn go(uid: Option<u32>) -> bool {
    match way(&sessions::running(), uid) {
        Some(Way::Console(n)) => console(n),
        Some(Way::New(n)) => {
            window_command("lock", "");
            return start(n, uid);
        }
        None => return false,
    }
    true
}
/// The only part that depends on the init system. Its rules let the person at the computer
/// start this unit and nothing else.
fn start(n: i32, uid: Option<u32>) -> bool {
    let person = uid.map_or(String::new(), |u| format!("-{u}"));
    Command::new("dbus-send")
        .args([
            "--system",
            "--print-reply",
            "--dest=org.freedesktop.systemd1",
            "/org/freedesktop/systemd1",
            "org.freedesktop.systemd1.Manager.StartUnit",
            &format!("string:luma-switch@{n}{person}.service"),
            "string:replace",
        ])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
impl Desk {
    pub fn switch_user(uid: Option<u32>, cx: &mut Context<Self>) {
        cx.background_executor()
            .spawn(async move {
                if !go(uid) {
                    eprintln!("Luma: another login screen could not be opened");
                }
            })
            .detach();
    }
}
/// Everyone who can be chosen. Empty when there is nobody to change to.
pub fn people() -> Vec<Account> {
    if !available() {
        return Vec::new();
    }
    let all = accounts::list();
    if all.len() > 1 { all } else { Vec::new() }
}

#[::core::prelude::v1::test]
fn reuses_sessions_before_opening_consoles() {
    let at = |uid, console| Session { uid, console };
    let all = [at(1000, 7), at(1001, 8)];
    assert_eq!(way(&all, Some(1001)), Some(Way::Console(8)));
    assert_eq!(way(&all, Some(1002)), Some(Way::New(9)));
    assert_eq!(way(&all, None), Some(Way::New(9)));
    assert_eq!(way(&[at(101, 7), at(1001, 8)], None), Some(Way::Console(7)));
    // A login screen that waits serves anyone.
    assert_eq!(way(&[at(101, 7), at(1001, 8)], Some(1002)), Some(Way::Console(7)));
    let full: Vec<_> = (7..=12).map(|n| at(1000 + n as u32, n)).collect();
    assert_eq!(way(&full, None), None);
}
