//! The compositor owns the lock. A helper can authenticate once, never paint or route input.
use super::*;
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    process::{Child, Command, Stdio},
};
mod auth;
#[cfg(not(feature = "vulkan-lab"))]
mod face;

const BUSY: u8 = 254;
const SUCCESS: u8 = 255;
const VERIFIED: i32 = 42;

pub fn authenticate() -> ! {
    std::process::exit(if auth::run().is_some() { VERIFIED } else { 1 })
}
struct Attempt {
    child: Child,
    channel: UnixStream,
    deadline: Instant,
    verified: bool,
}
impl Drop for Attempt {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Attempt {
    fn spawn() -> std::io::Result<Self> {
        let (channel, peer) = UnixStream::pair()?;
        channel.set_nonblocking(true)?;
        let child = Command::new("/proc/self/exe")
            .arg("--lock-auth")
            .stdin(Stdio::from(OwnedFd::from(peer.try_clone()?)))
            .stdout(Stdio::from(OwnedFd::from(peer)))
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            child,
            channel,
            deadline: Instant::now() + Duration::from_secs(90),
            verified: false,
        })
    }
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Status {
    #[default]
    Ready,
    Checking,
    Failed,
}
#[derive(Default)]
pub(super) struct Lock {
    attempt: Option<Attempt>,
    retry: Option<Instant>,
    status: Status,
    count: u8,
    #[cfg(not(feature = "vulkan-lab"))]
    face: face::Face,
}
impl Lock {
    pub fn fd(&self) -> i32 {
        self.attempt.as_ref().map_or(-1, |a| a.channel.as_raw_fd())
    }
    pub fn wake(&self) -> Option<Instant> {
        let auth = self.attempt.as_ref().map(|a| a.deadline);
        #[cfg(not(feature = "vulkan-lab"))]
        return auth.into_iter().chain(self.face.wake()).min();
        #[cfg(feature = "vulkan-lab")]
        auth
    }
    fn fail(&mut self) {
        self.attempt = None;
        self.status = Status::Failed;
        self.count = 0;
        self.retry = Some(Instant::now() + Duration::from_secs(1));
    }
    pub fn key(&mut self, code: u32, pressed: bool) {
        if !(8..=255).contains(&code)
            || self.retry.is_some_and(|t| Instant::now() < t)
            || self.status == Status::Checking
        {
            return;
        }
        if self.attempt.is_none() {
            if !pressed {
                return;
            }
            self.status = Status::Ready;
            self.count = 0;
            self.attempt = Attempt::spawn().ok();
        }
        if !self
            .attempt
            .as_mut()
            .is_some_and(|a| a.channel.write(&[code as u8, pressed as u8]).ok() == Some(2))
        {
            self.fail();
        }
    }
    fn poll(&mut self) -> bool {
        let Some(a) = &mut self.attempt else {
            return false;
        };
        if Instant::now() >= a.deadline {
            self.fail();
            return false;
        }
        loop {
            let mut value = [0];
            match a.channel.read(&mut value) {
                Ok(1) => match value[0] {
                    BUSY => {
                        self.status = Status::Checking;
                        a.deadline = Instant::now() + Duration::from_secs(20);
                    }
                    SUCCESS if self.status == Status::Checking => a.verified = true,
                    v @ 0..=20 if self.status == Status::Ready => self.count = v,
                    _ => break,
                },
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return false,
                Ok(0) if a.verified => {
                    // EOF alone (including a crash) is never proof of authentication.
                    if a.child.wait().is_ok_and(|s| s.code() == Some(VERIFIED)) {
                        return true;
                    }
                    break;
                }
                _ => break,
            }
        }
        self.fail();
        false
    }
}
/// PAM refuses empty and disabled passwords, as on live media. A lock would never open again.
fn can_unlock() -> bool {
    let report = Command::new("/usr/bin/passwd").arg("-S").output();
    let report = report.map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    usable(&report.unwrap_or_default())
}
fn usable(report: &str) -> bool {
    !matches!(report.split_whitespace().nth(1), Some("NP" | "L"))
}
#[test]
fn never_locks_without_a_usable_password() {
    assert!(usable("ana P 2027-01-01 0 99999 7 -1") && usable(""));
    assert!(!usable("luma NP 2027-01-01 0 99999 7 -1") && !usable("luma L 2027-01-01"));
}
impl App {
    pub(super) fn lock_screen(&mut self, time: u32) {
        if self.lock.is_some() || !can_unlock() {
            return;
        }
        self.suspend_input(time);
        self.desktops.last_press = None;
        self.lock = Some(Lock::default());
        self.dirty = true;
    }
    /// The only control besides the password. The panel, still running below, opens the
    /// login screen on another console.
    #[cfg(feature = "monitor")]
    pub(super) fn lock_click(&mut self) {
        #[cfg(not(feature = "vulkan-lab"))]
        if let Some(view) = self.views().iter().find(|v| v.rect.to_f64().contains(self.pointer))
            && self.lock.as_ref().is_some_and(|l| l.face.switch)
            && face::button(view.rect).to_f64().contains(self.pointer)
        {
            self.notify_panel("switch-user");
        }
    }
    pub(super) fn check_lock(&mut self) {
        let Some(lock) = &mut self.lock else { return };
        let old = (lock.count, lock.status);
        if lock.poll() {
            self.lock = None;
            self.resume_input();
            self.dirty = true;
            return;
        }
        self.dirty |= old != (lock.count, lock.status);
        #[cfg(not(feature = "vulkan-lab"))]
        {
            self.dirty |= lock.face.update(&mut self.renderer);
        }
    }
}
