//! Open Luma's terminal, with Ptyxis when it is missing or fails to start.
use std::{
    ffi::{OsStr, OsString},
    os::unix::process::ExitStatusExt,
    path::PathBuf,
    process::{Command, ExitStatus},
    time::{Duration, Instant},
};

const NAME: &str = "luma-terminal";
const FALLBACK: &str = "ptyxis";
const STARTUP: Duration = Duration::from_secs(5);

/// Prefer the build next to the panel. LUMA_NATIVE_TERMINAL=0 selects the fallback.
fn native(setting: Option<&OsStr>, beside: Option<PathBuf>, installed: bool) -> Option<OsString> {
    if setting == Some(OsStr::new("0")) {
        return None;
    }
    beside
        .map(PathBuf::into_os_string)
        .or_else(|| installed.then(|| NAME.into()))
}

/// Closing the window or ending the session is not a failed start.
fn failed(status: ExitStatus, ran: Duration) -> bool {
    let stopped = matches!(status.signal(), Some(1 | 2 | 9 | 15)); // HUP, INT, KILL, TERM
    !status.success() && !stopped && ran < STARTUP
}

/// Blocks until the terminal closes. Call from a background task.
pub fn run() {
    let beside = std::env::current_exe()
        .map(|p| p.with_file_name(NAME))
        .ok()
        .filter(|p| p.is_file());
    let setting = std::env::var_os("LUMA_NATIVE_TERMINAL");
    let installed = super::applications::executable(NAME);
    if let Some(command) = native(setting.as_deref(), beside, installed) {
        let start = Instant::now();
        match Command::new(command).status() {
            Ok(status) if !failed(status, start.elapsed()) => return,
            result => eprintln!("Luma's terminal did not start ({result:?}). Opening {FALLBACK}."),
        }
    }
    if let Err(e) = Command::new(FALLBACK).status() {
        eprintln!("{FALLBACK}: {e}");
    }
}

#[test]
fn prefers_the_local_build_and_honors_the_setting() {
    let local = || Some(PathBuf::from("/opt/luma/luma-terminal"));
    assert_eq!(
        native(None, local(), true),
        Some("/opt/luma/luma-terminal".into())
    );
    assert_eq!(native(Some(OsStr::new("1")), None, true), Some(NAME.into()));
    assert_eq!(native(None, None, false), None);
    assert_eq!(native(Some(OsStr::new("0")), local(), true), None);
}

#[test]
fn only_an_early_failure_opens_the_fallback() {
    let early = Duration::from_millis(100);
    assert!(!failed(ExitStatus::from_raw(0), early));
    assert!(failed(ExitStatus::from_raw(1 << 8), early));
    assert!(failed(ExitStatus::from_raw(6), early)); // SIGABRT
    assert!(!failed(ExitStatus::from_raw(15), early)); // SIGTERM
    assert!(!failed(ExitStatus::from_raw(1 << 8), STARTUP));
}
