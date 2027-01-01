//! Linux/glibc 2.36+. Own both descriptors until the reader stops.
use portable_pty::{Child, MasterPty};
use std::io;
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

unsafe extern "C" {
    fn pidfd_open(pid: i32, flags: u32) -> i32;
    fn poll(fds: *mut PollFd, count: usize, timeout: i32) -> i32;
}

pub struct Watch {
    master: OwnedFd,
    process: OwnedFd,
}
impl Watch {
    pub fn new(master: &dyn MasterPty, child: &dyn Child) -> io::Result<Self> {
        let fd = master
            .as_raw_fd()
            .ok_or_else(|| io::Error::other("missing PTY"))?;
        let pid = child
            .process_id()
            .ok_or_else(|| io::Error::other("missing shell PID"))?;
        // SAFETY: the master owns fd throughout the duplication.
        let master = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()?;
        // SAFETY: no pointers. The child is owned and has not been reaped.
        let raw = unsafe { pidfd_open(pid as i32, 0) };
        if raw < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a successful pidfd_open returns a new owned descriptor.
        let process = unsafe { OwnedFd::from_raw_fd(raw) };
        Ok(Self { master, process })
    }

    pub fn readable(&self) -> bool {
        let mut fds = [&self.master, &self.process].map(|f| PollFd {
            fd: f.as_raw_fd(),
            events: 1,
            revents: 0, // POLLIN
        });
        loop {
            // SAFETY: the array has the Linux pollfd ABI and both fds stay live.
            if unsafe { poll(fds.as_mut_ptr(), fds.len(), -1) } >= 0 {
                return fds[1].revents == 0 && fds[0].revents & 1 != 0;
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return false;
            }
        }
    }
}
