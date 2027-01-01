//! Optional single-controller input for a disposable physical lab. No network listener.
//! The session owner transports six-byte records over SSH. There are no shell commands.
use super::App;
use std::{
    io::{self, Read},
    os::{
        fd::AsRawFd,
        unix::net::{UnixListener, UnixStream},
    },
    path::Path,
};

#[derive(Debug, PartialEq)]
enum Event {
    Reset,
    Key(u8, bool),
    Pointer(u16, u16, u8),
}

fn decode(b: [u8; 6], (w, h): (u16, u16)) -> Option<Event> {
    let [op, flags, a, b, c, d] = b;
    let x = u16::from_be_bytes([a, b]);
    let y = u16::from_be_bytes([c, d]);
    match op {
        0 if flags == 0 && x == 0 && y == 0 => Some(Event::Reset),
        // XKB keycodes. Exclude F12 (lab exit), power and virtual terminal keys.
        1 if flags <= 1 && y == 0 && matches!(x,9..=66|79..=94|104..=119|133..=135) => {
            Some(Event::Key(x as u8, flags == 1))
        }
        2 if flags < 24 && x < w && y < h => Some(Event::Pointer(x, y, flags)),
        _ => None,
    }
}

pub struct Controller {
    listener: UnixListener,
    stream: Option<UnixStream>,
    keys: [bool; 256],
    buttons: u8,
    partial: [u8; 6],
    used: usize,
}

impl Controller {
    pub fn listen(dir: &Path) -> io::Result<Self> {
        let listener = UnixListener::bind(dir.join("lab-input"))?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            stream: None,
            keys: [false; 256],
            buttons: 0,
            partial: [0; 6],
            used: 0,
        })
    }
    pub fn fd(&self) -> i32 {
        self.stream
            .as_ref()
            .map_or_else(|| self.listener.as_raw_fd(), AsRawFd::as_raw_fd)
    }
    fn reset(&mut self, app: &mut App, time: u32) {
        for (k, held) in self.keys.iter_mut().enumerate() {
            if std::mem::take(held) {
                app.key(k as u32, false, time);
            }
        }
        if std::mem::take(&mut self.buttons) != 0 {
            let p = app.pointer.to_physical(app.scale);
            app.mouse(p.x as u16, p.y as u16, 0, time);
            app.dirty = true;
        }
    }
    pub fn dispatch(&mut self, app: &mut App, point: &mut (f64, f64), size: (u16, u16), time: u32) {
        if self.stream.is_none() {
            if let Ok((client, _)) = self.listener.accept()
                && client.set_nonblocking(true).is_ok()
            {
                self.stream = Some(client);
            }
            return;
        }
        // Bound input work so a busy controller cannot starve presentation.
        for _ in 0..64 {
            let stream = self.stream.as_mut().unwrap();
            match stream.read(&mut self.partial[self.used..]) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                Err(_) | Ok(0) => return self.disconnect(app, time),
                Ok(n) => self.used += n,
            }
            if self.used < 6 {
                continue;
            }
            self.used = 0;
            match decode(self.partial, size) {
                None => return self.disconnect(app, time),
                Some(Event::Reset) => self.reset(app, time),
                Some(Event::Key(k, down)) => {
                    if self.keys[k as usize] == down {
                        continue;
                    }
                    if down
                        && app
                            .seat
                            .get_keyboard()
                            .unwrap()
                            .pressed_keys()
                            .iter()
                            .any(|v| v.raw() == k as u32)
                    {
                        continue;
                    }
                    self.keys[k as usize] = down;
                    app.key(k as u32, down, time);
                }
                Some(Event::Pointer(x, y, mask)) => {
                    if app.buttons & 7 != self.buttons {
                        continue;
                    }
                    *point = (x as f64, y as f64);
                    self.buttons = mask & 7;
                    app.mouse(x, y, mask, time);
                    if mask & 24 != 0 {
                        app.mouse(x, y, self.buttons, time)
                    }
                    app.dirty = true;
                }
            }
        }
    }
    /// The seat is gone and the app has already released everything held.
    pub fn suspend(&mut self) {
        self.stream = None;
        self.used = 0;
        self.keys.fill(false);
        self.buttons = 0;
    }
    fn disconnect(&mut self, app: &mut App, time: u32) {
        self.stream = None;
        self.used = 0;
        self.reset(app, time);
    }
}

#[test]
fn validates_input() {
    let size = (1920, 1080);
    assert_eq!(
        decode([1, 1, 0, 133, 0, 0], size),
        Some(Event::Key(133, true))
    );
    assert_eq!(
        decode([2, 1, 7, 127, 4, 55], size),
        Some(Event::Pointer(1919, 1079, 1))
    );
    for b in [
        [2, 0, 7, 128, 0, 0],
        [2, 0, 0, 0, 4, 56],
        [1, 1, 0, 96, 0, 0],
        [1, 2, 0, 65, 0, 0],
        [3, 1, 0, 0, 0, 0],
    ] {
        assert_eq!(decode(b, size), None);
    }
}
