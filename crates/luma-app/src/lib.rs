//! Session-local activation before GPUI startup. No resident broker.
use gpui::App;
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const LIMIT: usize = 65536;
const TIMEOUT: Duration = Duration::from_secs(8);
pub type Request = Vec<OsString>;
pub struct Primary {
    listener: UnixListener,
    _lock: File,
    path: PathBuf,
}
impl Drop for Primary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn encode(args: &Request) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    for arg in args {
        if arg.as_bytes().contains(&0) || data.len() + arg.len() + 1 > LIMIT {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        data.extend(arg.as_bytes());
        data.push(0);
    }
    Ok(data)
}

fn receive(stream: &mut UnixStream) -> io::Result<Request> {
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut data = Vec::new();
    stream.take(LIMIT as u64 + 1).read_to_end(&mut data)?;
    if data.len() > LIMIT || (!data.is_empty() && data.last() != Some(&0)) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if data.is_empty() {
        return Ok(Vec::new());
    }
    data.pop(); // Remove only the final separator, preserving empty program arguments.
    Ok(data
        .split(|c| *c == 0)
        .map(|s| OsString::from_vec(s.to_vec()))
        .collect())
}

fn claim(path: PathBuf, args: &Request) -> io::Result<Option<Primary>> {
    let data = encode(args)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path.with_extension("lock"))?;
    let until = Instant::now() + TIMEOUT;
    loop {
        match lock.try_lock() {
            Ok(()) => {
                match fs::remove_file(&path) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
                let listener = UnixListener::bind(&path)?;
                return Ok(Some(Primary {
                    listener,
                    _lock: lock,
                    path,
                }));
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
            Err(std::fs::TryLockError::WouldBlock) => {}
        }
        match UnixStream::connect(&path) {
            Ok(mut s) => {
                s.set_write_timeout(Some(TIMEOUT))?;
                s.set_read_timeout(Some(TIMEOUT))?;
                s.write_all(&data)?;
                s.shutdown(std::net::Shutdown::Write)?;
                let mut ack = [0];
                s.read_exact(&mut ack)?;
                return if ack == [1] {
                    Ok(None)
                } else {
                    Err(io::ErrorKind::ConnectionAborted.into())
                };
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) && Instant::now() < until =>
            {
                std::thread::sleep(Duration::from_millis(10))
            }
            Err(e) => return Err(e),
        }
    }
}

pub fn activate(id: &str, args: &Request) -> io::Result<Option<Primary>> {
    let runtime =
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?);
    let display = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| "wayland-0".into());
    let socket = fs::metadata(runtime.join(display))?;
    let dir = runtime.join("luma-app");
    use std::os::unix::fs::DirBuilderExt;
    match fs::DirBuilder::new().mode(0o700).create(&dir) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let meta = fs::symlink_metadata(&dir)?;
    if !meta.is_dir()
        || meta.mode() & 0o077 != 0
        || meta.uid() != fs::metadata(&runtime)?.uid()
        || !runtime.is_absolute()
        || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.')
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    claim(
        dir.join(format!("{id}-{:x}-{:x}.sock", socket.dev(), socket.ino())),
        args,
    )
}

impl Primary {
    pub fn listen(self, cx: &mut App, mut dispatch: impl FnMut(Request, &mut App) + 'static) {
        let (tx, rx) = async_channel::bounded(16);
        std::thread::spawn(move || {
            let owner = self;
            for mut s in owner.listener.incoming().flatten() {
                if let Ok(args) = receive(&mut s)
                    && tx.send_blocking((args, s)).is_err()
                {
                    break;
                }
            }
        });
        cx.spawn(async move |cx| {
            while let Ok((args, mut stream)) = rx.recv().await {
                cx.update(|cx| dispatch(args, cx));
                let _ = stream.write_all(&[1]);
            }
        })
        .detach();
    }
}

/// One message each time something in a folder changes. Nothing polls.
pub fn watch(dir: &Path) -> io::Result<async_channel::Receiver<()>> {
    use std::{ffi::CString, fs::File, io::Read, os::unix::ffi::OsStrExt, os::unix::io::FromRawFd};
    unsafe extern "C" {
        fn inotify_init1(flags: i32) -> i32;
        fn inotify_add_watch(fd: i32, path: *const std::ffi::c_char, mask: u32) -> i32;
    }
    const CLOSE_ON_EXEC: i32 = 0o2_000_000;
    // Attributes, finished writes, moves in and out, creation and deletion.
    const MASK: u32 = 0x4 | 0x8 | 0x40 | 0x80 | 0x100 | 0x200 | 0x400;
    let name = CString::new(dir.as_os_str().as_bytes())?;
    // SAFETY: no pointers. A valid descriptor is owned by the file at once.
    let fd = unsafe { inotify_init1(CLOSE_ON_EXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut events = unsafe { File::from_raw_fd(fd) };
    // SAFETY: the name is a terminated string that outlives the call.
    if unsafe { inotify_add_watch(fd, name.as_ptr(), MASK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        while events.read(&mut buffer).is_ok_and(|n| n > 0) {
            // A message already waiting covers this change too.
            if let Err(async_channel::TrySendError::Closed(_)) = tx.try_send(()) {
                break;
            }
        }
    });
    Ok(rx)
}

pub fn paths(args: impl Iterator<Item = OsString>) -> io::Result<Request> {
    let cwd = std::env::current_dir()?;
    Ok(args
        .map(|p| {
            if p == "--new" {
                p
            } else {
                cwd.join(Path::new(&p)).into_os_string()
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_then_restart() {
        let path = std::env::temp_dir().join(format!("app-{}.sock", std::process::id()));
        let args = vec![
            OsString::from_vec(vec![255]),
            "two words".into(),
            OsString::new(),
        ];
        let owner = claim(path.clone(), &args).unwrap().unwrap();
        let p = path.clone();
        let a = args.clone();
        let client = std::thread::spawn(move || assert!(claim(p, &a).unwrap().is_none()));
        let (mut stream, _) = owner.listener.accept().unwrap();
        assert_eq!(receive(&mut stream).unwrap(), args);
        stream.write_all(&[1]).unwrap();
        client.join().unwrap();
        drop(owner);
        drop(UnixListener::bind(&path).unwrap());
        assert!(claim(path.clone(), &args).unwrap().is_some());
        fs::remove_file(path.with_extension("lock")).unwrap();
    }
}
