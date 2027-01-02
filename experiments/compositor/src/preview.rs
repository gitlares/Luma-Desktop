//! Optional lab transport for noVNC, restricted to a private Unix socket.
//! The compositor never waits for the viewer. At most one pending frame.
use super::*;
use std::{
    io::{self, Read, Write},
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
struct Viewer {
    connected: AtomicBool,
    pixels: Mutex<Option<Vec<u8>>>,
    size: Mutex<(u16, u16)>,
}
pub struct Preview {
    viewer: Arc<Viewer>,
    capture: bool,
}
impl Preview {
    pub fn new(dir: &Path, width: i32, height: i32) -> Result<Self> {
        let viewer = Arc::new(Viewer {
            size: Mutex::new((width as u16, height as u16)),
            ..Default::default()
        });
        if std::env::var_os("LUMA_PREVIEW").is_some() {
            let m = dir.metadata()?;
            if m.permissions().mode() & 0o077 != 0 || m.uid() != unsafe { libc::geteuid() } {
                return Err("Private runtime directory required".into());
            }
            let listener = UnixListener::bind(dir.join("preview.sock"))?;
            let control = UnixDatagram::unbound()?;
            control.connect(dir.join("luma-control"))?;
            let shared = viewer.clone();
            std::thread::spawn(move || {
                for mut client in listener.incoming().flatten() {
                    let _ = serve(&mut client, &control, &shared);
                    shared.connected.store(false, Ordering::Release);
                    shared.pixels.lock().unwrap().take();
                    let _ = control.send(b"reset");
                }
            });
        }
        Ok(Self {
            viewer,
            capture: false,
        })
    }
    /// A viewer learns the size when it connects, so the current one has to connect again.
    pub fn resize(&mut self, width: i32, height: i32) {
        *self.viewer.size.lock().unwrap() = (width as u16, height as u16);
        self.viewer.pixels.lock().unwrap().take();
    }
    pub fn request(&mut self) {
        self.capture = true
    }
    pub fn needed(&self, changed: bool) -> bool {
        (changed || self.capture) && self.viewer.connected.load(Ordering::Acquire)
    }
    pub fn send(&mut self, data: &[u8]) {
        self.capture = false;
        *self.viewer.pixels.lock().unwrap() = Some(data.to_owned());
    }
}

fn read<const N: usize>(s: &mut UnixStream) -> io::Result<[u8; N]> {
    let mut b = [0; N];
    s.read_exact(&mut b)?;
    Ok(b)
}
const RGB: [u8; 16] = [32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 0, 8, 16, 0, 0, 0];

fn serve(
    s: &mut UnixStream,
    control: &UnixDatagram,
    viewer: &Viewer,
) -> io::Result<()> {
    let (w, h) = *viewer.size.lock().unwrap();
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    s.write_all(b"RFB 003.008\n")?;
    if read::<12>(s)? != *b"RFB 003.008\n" {
        return Ok(());
    }
    s.write_all(&[1, 1])?;
    if read::<1>(s)? != [1] {
        return Ok(());
    }
    s.write_all(&[0; 4])?;
    read::<1>(s)?;
    s.write_all(&w.to_be_bytes())?;
    s.write_all(&h.to_be_bytes())?;
    s.write_all(&RGB)?;
    s.write_all(&4u32.to_be_bytes())?;
    s.write_all(b"Luma")?;
    viewer.connected.store(true, Ordering::Release);
    let mut pending = false;
    let mut previous = vec![];
    loop {
        if *viewer.size.lock().unwrap() != (w, h) {
            return Ok(());
        }
        if pending {
            let frame = viewer.pixels.lock().unwrap().take();
            if let Some(data) = frame {
                if update(s, &data, &previous, w, h)? {
                    pending = false
                }
                previous = data;
            }
        }
        s.set_read_timeout(Some(Duration::from_millis(25)))?;
        let kind = match read::<1>(s) {
            Ok([kind]) => kind,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        };
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        match kind {
            0 => {
                let format = read::<19>(s)?;
                if format[3..16] != RGB[..13] {
                    return Ok(());
                }
            }
            2 => {
                let [_, hi, lo] = read::<3>(s)?;
                let n = u16::from_be_bytes([hi, lo]);
                if n > 256 {
                    return Ok(());
                }
                for _ in 0..n {
                    read::<4>(s)?;
                }
            }
            3 => {
                let request = read::<9>(s)?;
                if request[0] == 0 || previous.is_empty() {
                    previous.clear();
                    control.send(b"capture")?;
                }
                pending = true;
            }
            4 => {
                let [down, _, _, a, b, c, d] = read::<7>(s)?;
                if let Some(code) = xkb_code(u32::from_be_bytes([a, b, c, d])) {
                    control.send(format!("key {code} {down}").as_bytes())?;
                }
            }
            5 => {
                let [mask, a, b, c, d] = read::<5>(s)?;
                let x = u16::from_be_bytes([a, b]).min(w - 1);
                let y = u16::from_be_bytes([c, d]).min(h - 1);
                control.send(format!("pointer {x} {y} {mask}").as_bytes())?;
            }
            6 => {
                // Discard clipboard packets. The preview does not share clipboards.
                let [_, _, _, a, b, c, d] = read::<7>(s)?;
                let len = u32::from_be_bytes([a, b, c, d]);
                if len > 1048576 {
                    return Ok(());
                }
                io::copy(&mut s.take(len as u64), &mut io::sink())?;
            }
            _ => return Ok(()),
        }
    }
}

// Send changed scanlines only. The preview is not involved in benchmark runs.
fn update(s: &mut UnixStream, data: &[u8], old: &[u8], w: u16, h: u16) -> io::Result<bool> {
    let stride = w as usize * 4;
    let differs = |row: &usize| {
        let range = row * stride..(row + 1) * stride;
        old.get(range.clone()) != data.get(range)
    };
    let mut rows = (0..h as usize).filter(differs);
    let Some(start) = rows.next() else {
        return Ok(false);
    };
    let end = rows.next_back().unwrap_or(start) + 1;
    s.write_all(&[0, 0, 0, 1, 0, 0])?;
    s.write_all(&(start as u16).to_be_bytes())?;
    s.write_all(&w.to_be_bytes())?;
    s.write_all(&((end - start) as u16).to_be_bytes())?;
    s.write_all(&[0; 4])?;
    s.write_all(&data[start * stride..end * stride])?;
    Ok(true)
}

// US physical layout for the virtual test seat only. Map both Meta and Super.
fn xkb_code(key: u32) -> Option<u32> {
    for (base, chars) in [
        (10, "1234567890-="),
        (24, "qwertyuiop[]"),
        (38, "asdfghjkl;'`"),
        (52, "zxcvbnm,./"),
        (10, "!@#$%^&*()_+"),
    ] {
        if let Some(i) = chars
            .chars()
            .position(|c| c as u32 == key || c.to_ascii_uppercase() as u32 == key)
        {
            return Some(base + i as u32);
        }
    }
    Some(match key {
        32 => 65,
        0xff08 => 22,
        0xff09 => 23,
        0xff0d => 36,
        0xff1b => 9,
        0xffe1 => 50,
        0xffe2 => 62,
        0xffe3 => 37,
        0xffe4 => 105,
        0xffe7 | 0xffeb => 133,
        0xffe8 | 0xffec => 134,
        0xffe9 => 64,
        0xffea => 108,
        0xff51 => 113,
        0xff52 => 111,
        0xff53 => 114,
        0xff54 => 116,
        0xffff => 119,
        _ => return None,
    })
}
