//! Notices that the computer slept or its clock was set, without a bus, process or polling.
//! The kernel cancels a wall-clock timer that never expires whenever either one happens.
use std::{
    io::{Error, Result},
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    time::Duration,
};

pub struct Wake {
    timer: OwnedFd,
    asleep: Duration,
}
#[derive(Debug, PartialEq)]
pub enum Change {
    Clock,
    Slept(Duration),
}

fn clock(id: libc::clockid_t) -> Duration {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(id, &mut now) };
    Duration::new(now.tv_sec as u64, now.tv_nsec as u32)
}
/// Time spent asleep since boot. Only this clock pair differs by it.
fn asleep() -> Duration {
    let awake = clock(libc::CLOCK_MONOTONIC);
    clock(libc::CLOCK_BOOTTIME).saturating_sub(awake)
}
fn compare(before: Duration, now: Duration) -> Change {
    let slept = now.saturating_sub(before);
    // The two reads are a moment apart.
    if slept < Duration::from_millis(50) {
        Change::Clock
    } else {
        Change::Slept(slept)
    }
}
impl Wake {
    pub fn new() -> Result<Self> {
        let flags = libc::TFD_NONBLOCK | libc::TFD_CLOEXEC;
        let fd = unsafe { libc::timerfd_create(libc::CLOCK_REALTIME, flags) };
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        let wake = Self {
            timer: unsafe { OwnedFd::from_raw_fd(fd) },
            asleep: asleep(),
        };
        wake.arm()?;
        Ok(wake)
    }
    pub fn fd(&self) -> RawFd {
        self.timer.as_raw_fd()
    }
    fn arm(&self) -> Result<()> {
        let mut never: libc::itimerspec = unsafe { std::mem::zeroed() };
        never.it_value.tv_sec = libc::time_t::MAX;
        let flags = libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET;
        match unsafe { libc::timerfd_settime(self.fd(), flags, &never, std::ptr::null_mut()) } {
            0 => Ok(()),
            _ => Err(Error::last_os_error()),
        }
    }
    /// Call when the descriptor is ready.
    pub fn take(&mut self) -> Result<Option<Change>> {
        let mut count = 0u64;
        let n = unsafe { libc::read(self.fd(), (&raw mut count).cast(), 8) };
        if n >= 0 || Error::last_os_error().raw_os_error() != Some(libc::ECANCELED) {
            return Ok(None);
        }
        // Arm first, so a change from here on is not missed.
        self.arm()?;
        let now = asleep();
        let change = compare(self.asleep, now);
        self.asleep = now;
        Ok(Some(change))
    }
}

#[test]
fn sleep_differs_from_a_clock_change() {
    let t = Duration::from_secs;
    assert_eq!(compare(t(5), t(5)), Change::Clock);
    assert_eq!(
        compare(t(5), t(5) + Duration::from_micros(9)),
        Change::Clock
    );
    assert_eq!(compare(t(5), t(35)), Change::Slept(t(30)));
}
#[test]
fn the_timer_is_silent_while_nothing_changes() {
    let mut wake = Wake::new().unwrap();
    let mut fd = libc::pollfd {
        fd: wake.fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    assert_eq!(unsafe { libc::poll(&mut fd, 1, 50) }, 0);
    assert_eq!(wake.take().unwrap(), None);
}
