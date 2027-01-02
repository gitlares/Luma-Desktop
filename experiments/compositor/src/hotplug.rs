//! Hears about displays being plugged in and out from the kernel itself, without udev or polling.
use std::{
    io::{Error, ErrorKind, Result},
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
};

pub struct Hotplug(OwnedFd);

/// Messages are an action and path followed by NUL-separated properties.
fn is_display(message: &[u8]) -> bool {
    let has = |want: &[u8]| message.split(|b| *b == 0).any(|p| p == want);
    has(b"SUBSYSTEM=drm") && has(b"HOTPLUG=1")
}
impl Hotplug {
    pub fn new() -> Result<Self> {
        let kind = libc::SOCK_RAW | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK;
        let fd = unsafe { libc::socket(libc::AF_NETLINK, kind, libc::NETLINK_KOBJECT_UEVENT) };
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        let socket = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut address: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
        address.nl_family = libc::AF_NETLINK as _;
        address.nl_groups = 1; // Kernel events. Group 2 carries those repeated by udev.
        let size = size_of_val(&address) as _;
        if unsafe { libc::bind(fd, (&raw const address).cast(), size) } < 0 {
            return Err(Error::last_os_error());
        }
        Ok(Self(socket))
    }
    pub fn fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }
    /// Empties the queue and returns whether a display may have changed.
    pub fn take(&mut self) -> Result<bool> {
        let (mut data, mut changed) = ([0u8; 4096], false);
        loop {
            let n = unsafe { libc::recv(self.fd(), data.as_mut_ptr().cast(), data.len(), 0) };
            if n >= 0 {
                changed |= is_display(&data[..n as usize]);
                continue;
            }
            let e = Error::last_os_error();
            match (e.kind(), e.raw_os_error()) {
                (ErrorKind::WouldBlock, _) => return Ok(changed),
                (ErrorKind::Interrupted, _) => (),
                // Some messages were lost. Look at the displays to be sure.
                (_, Some(libc::ENOBUFS)) => changed = true,
                _ => return Err(e),
            }
        }
    }
}

#[test]
fn only_display_changes_count() {
    let plug =
        b"change@/devices/pci/drm/card1\0ACTION=change\0SUBSYSTEM=drm\0HOTPLUG=1\0SEQNUM=9\0";
    assert!(is_display(plug));
    assert!(!is_display(
        b"change@/devices/drm/card1\0SUBSYSTEM=drm\0LEASE=1\0"
    ));
    assert!(!is_display(
        b"add@/devices/usb1\0SUBSYSTEM=usb\0HOTPLUG=1\0"
    ));
}
#[test]
fn a_quiet_socket_reports_nothing() {
    Hotplug::new().unwrap().take().unwrap();
}
