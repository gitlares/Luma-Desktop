//! Luma sessions on this computer. The kernel already knows them: each compositor runs as its
//! owner, on the console that the login manager gave it. So no service has to keep a list.
use std::{fs, os::unix::fs::MetadataExt};

/// The login manager starts here. Further people get the consoles after it.
#[allow(dead_code)]
pub const FIRST: i32 = 7;
#[allow(dead_code)]
pub const MORE: std::ops::RangeInclusive<i32> = 8..=12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Session {
    pub uid: u32,
    pub console: i32,
}
/// The console in the contents of /proc/PID/stat, for processes of the compositor.
fn console(stat: &str) -> Option<i32> {
    let (name, rest) = stat.split_once('(')?.1.rsplit_once(')')?;
    let device: i32 = rest.split_whitespace().nth(4)?.parse().ok()?;
    // Virtual consoles are character devices 4:1 to 4:63.
    (name == "luma-compositor" && device >> 8 == 4 && (1..64).contains(&(device & 0xff)))
        .then_some(device & 0xff)
}
pub fn running() -> Vec<Session> {
    let mut all = Vec::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        if !entry.file_name().as_encoded_bytes()[0].is_ascii_digit() {
            continue;
        }
        let found = fs::read_to_string(entry.path().join("stat"))
            .ok()
            .and_then(|stat| console(&stat));
        if let (Some(console), Ok(owner)) = (found, entry.metadata()) {
            let session = Session {
                uid: owner.uid(),
                console,
            };
            if !all.contains(&session) {
                all.push(session);
            }
        }
    }
    all
}

#[test]
fn reads_the_console_of_a_compositor() {
    let stat = |name, tty| format!("812 ({name}) S 1 812 812 {tty} 812 4194560 0");
    assert_eq!(console(&stat("luma-compositor", 1031)), Some(7));
    assert_eq!(console(&stat("bash", 1031)), None);
    // No terminal, a pseudo terminal and a serial port.
    for tty in [0, 34816, 1088] {
        assert_eq!(console(&stat("luma-compositor", tty)), None);
    }
    assert_eq!(console("broken"), None);
}
