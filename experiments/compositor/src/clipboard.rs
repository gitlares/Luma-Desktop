//! Adapt editing actions at the focused Wayland keyboard, never in the seat keymap.
use super::*;
use smithay::{
    backend::input::KeyState,
    input::keyboard::{KeyboardTarget, KeysymHandle, ModifiersState, keysyms::*},
};
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Desktop,
    Terminal,
    Pass,
}

fn role(text: &str) -> Role {
    let mut role = Role::Desktop;
    for line in text
        .lines()
        .map(str::trim)
        .skip_while(|s| *s != "[Desktop Entry]")
        .skip(1)
        .take_while(|s| !s.starts_with('['))
    {
        if matches!(
            line,
            "Hidden=true" | "X-Luma-Clipboard=native" | "Terminal=true"
        ) {
            return Role::Pass;
        }
        if let Some(categories) = line.strip_prefix("Categories=") {
            for category in categories.split(';') {
                match category {
                    "TerminalEmulator" => role = Role::Terminal,
                    "Game" | "RemoteAccess" | "Emulator" | "Virtualization" => return Role::Pass,
                    _ => {}
                }
            }
        }
    }
    role
}
type Roles = HashMap<String, Role>;
pub(super) struct Clipboard {
    roles: Arc<OnceLock<Roles>>,
    copy: Option<(ClientId, Instant)>,
    saved: Option<Saved>,
    outgoing: Option<Outgoing>,
}
impl Clipboard {
    pub(super) fn new() -> Self {
        let roles = Arc::new(OnceLock::new());
        let index = roles.clone();
        // One short-lived scan outside the frame loop. No I/O on keypress.
        let _ = std::thread::Builder::new()
            .name("luma-edit-roles".into())
            .spawn(move || {
                let mut map = Roles::new();
                desktop_entries::visit(&desktop_entries::roots(), |id, class, _, text| {
                    let kind = role(text);
                    for key in [id, class.as_str()].into_iter().filter(|k| !k.is_empty()) {
                        map.entry(key.to_ascii_lowercase())
                            .and_modify(|previous| {
                                if *previous != kind {
                                    *previous = Role::Pass
                                }
                            })
                            .or_insert(kind);
                    }
                });
                let _ = index.set(map);
            });
        Self {
            roles,
            copy: None,
            saved: None,
            outgoing: None,
        }
    }
}
#[allow(non_upper_case_globals)]
fn translate(role: Role, key: u32, m: ModifiersState) -> bool {
    m.logo
        && !m.ctrl
        && !m.alt
        && !m.shift
        && !m.iso_level3_shift
        && !m.iso_level5_shift
        && match role {
            Role::Desktop => matches!(key, KEY_c | KEY_C | KEY_v | KEY_V | KEY_x | KEY_X),
            Role::Terminal => matches!(key, KEY_c | KEY_C | KEY_v | KEY_V),
            Role::Pass => false,
        }
}
impl App {
    #[allow(non_upper_case_globals)]
    pub(super) fn forward_edit(
        &mut self,
        key: &KeysymHandle<'_>,
        mods: ModifiersState,
        time: u32,
    ) -> bool {
        if !mods.logo || self.cycle.is_some() || self.desktops.panel_menu {
            return false;
        }
        let sym = key.modified_sym().raw();
        if !translate(Role::Desktop, sym, mods) {
            return false;
        }
        let Some(kbd) = self.seat.get_keyboard() else {
            return false;
        };
        if kbd.is_grabbed() {
            return false;
        }
        let Some(surface) = kbd.current_focus() else {
            return false;
        };
        let Some(window) = self.find(&surface) else {
            return false;
        };
        let mut id = app_id(&window);
        let native = id.starts_with("org.luma.");
        id.make_ascii_lowercase();
        let role = if native {
            Role::Desktop
        } else {
            let Some(&role) = self.clipboard.roles.get().and_then(|map| map.get(&id)) else {
                return false;
            };
            role
        };
        if !translate(role, sym, mods) {
            return false;
        }
        if matches!(sym, KEY_c | KEY_C | KEY_x | KEY_X) {
            self.clipboard.copy = surface.client().map(|c| (c.id(), Instant::now()));
        }
        if native {
            return false;
        }
        let mut adapted = ModifiersState {
            logo: false,
            ctrl: true,
            shift: role == Role::Terminal,
            ..mods
        };
        {
            let xkb = key.xkb().lock().unwrap();
            // SAFETY: use the state only under the guard. Only the copied mask escapes.
            let mask = unsafe { adapted.serialize_back(xkb.state()) };
            adapted.serialized.depressed = mask.depressed;
        }
        let seat = self.seat.clone();
        // Send one balanced action. The physical release and repeats are consumed by
        // App::down. No fake modifier keys can leak into a different focused window.
        surface.modifiers(&seat, self, adapted, SERIAL_COUNTER.next_serial());
        for state in [KeyState::Pressed, KeyState::Released] {
            let serial = SERIAL_COUNTER.next_serial();
            if state == KeyState::Pressed {
                self.desktops.last_press = Some(serial);
            }
            kbd.input_forward(self, key.raw_code(), state, serial, time, false);
        }
        surface.modifiers(&seat, self, mods, SERIAL_COUNTER.next_serial());
        true
    }
}

use smithay::wayland::selection::{
    SelectionSource, SelectionTarget,
    data_device::{request_data_device_client_selection, set_data_device_selection},
};
use std::{
    fs::File,
    io::{ErrorKind, Read, Write},
    os::unix::{fs::FileTypeExt, net::UnixStream},
};

// The live owner always serves all formats directly. Retain at most one explicit
// Command-C/X selection in RAM for use after its client disconnects.
const LIMIT: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(3);
struct Saved {
    owner: Option<ClientId>,
    mime: String,
    bytes: Vec<u8>,
    read: Option<UnixStream>,
    started: bool,
    expires: Instant,
}
struct Outgoing {
    file: File,
    sent: usize,
    expires: Instant,
}

fn fallback(types: &[String]) -> Option<String> {
    // Unknown formats may include a password manager or confidentiality hint.
    if !types.iter().all(|t| {
        matches!(
            t.as_str(),
            "text/plain"
                | "text/plain;charset=utf-8"
                | "text/plain;charset=UTF-8"
                | "UTF8_STRING"
                | "TEXT"
                | "STRING"
                | "text/html"
                | "image/png"
                | "text/uri-list"
        )
    }) {
        return None;
    }
    [
        "image/png",
        "text/uri-list",
        "text/plain;charset=utf-8",
        "text/plain;charset=UTF-8",
        "text/plain",
    ]
    .into_iter()
    .find(|m| types.iter().any(|t| t == m))
    .map(str::to_owned)
}
impl SelectionHandler for App {
    type SelectionUserData = ();
    fn new_selection(
        &mut self,
        ty: SelectionTarget,
        source: Option<SelectionSource>,
        seat: Seat<Self>,
    ) {
        if ty != SelectionTarget::Clipboard {
            return;
        }
        let clip = &mut self.clipboard;
        clip.saved = None;
        clip.outgoing = None;
        let Some((owner, at)) = clip.copy.take() else {
            return;
        };
        if at.elapsed() > Duration::from_secs(1)
            || seat
                .get_keyboard()
                .and_then(|k| k.current_focus())
                .and_then(|s| s.client())
                .is_none_or(|c| c.id() != owner)
        {
            return;
        }
        let Some(mime) = source.and_then(|s| fallback(&s.mime_types())) else {
            return;
        };
        clip.saved = Some(Saved {
            owner: Some(owner),
            mime,
            bytes: Vec::new(),
            read: None,
            started: false,
            expires: Instant::now() + TIMEOUT,
        });
    }
    fn send_selection(
        &mut self,
        ty: SelectionTarget,
        mime: String,
        fd: OwnedFd,
        _: Seat<Self>,
        _: &(),
    ) {
        let clip = &mut self.clipboard;
        if ty != SelectionTarget::Clipboard
            || clip.outgoing.is_some()
            || !clip
                .saved
                .as_ref()
                .is_some_and(|s| s.owner.is_none() && s.mime == mime)
        {
            return;
        }
        let file = File::from(fd);
        if !file
            .metadata()
            .is_ok_and(|m| m.file_type().is_fifo() || m.file_type().is_socket())
        {
            return;
        }
        // SAFETY: the file owns the descriptor throughout both operations.
        unsafe {
            let flags = libc::fcntl(file.as_raw_fd(), libc::F_GETFL);
            if flags < 0
                || libc::fcntl(file.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) < 0
            {
                return;
            }
        }
        clip.outgoing = Some(Outgoing {
            file,
            sent: 0,
            expires: Instant::now() + TIMEOUT,
        });
    }
}
impl Saved {
    fn receive(&mut self, seat: &Seat<App>) -> std::io::Result<()> {
        // Smithay installs the offer after new_selection returns.
        if !self.started {
            let (reader, writer) = UnixStream::pair()?;
            reader.set_nonblocking(true)?;
            request_data_device_client_selection(seat, self.mime.clone(), writer.into())
                .map_err(std::io::Error::other)?;
            self.read = Some(reader);
            self.started = true;
        }
        let Some(reader) = &mut self.read else {
            return Ok(());
        };
        let mut block = [0; 16384];
        match reader.read(&mut block) {
            Ok(0) => self.read = None,
            Ok(n) if self.bytes.len() + n <= LIMIT => self.bytes.extend_from_slice(&block[..n]),
            Ok(_) => return Err(ErrorKind::InvalidData.into()),
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => return Err(e),
        }
        Ok(())
    }
}
impl Clipboard {
    pub(super) fn read_fd(&self) -> i32 {
        self.saved
            .as_ref()
            .and_then(|s| s.read.as_ref())
            .map_or(-1, AsRawFd::as_raw_fd)
    }
    pub(super) fn write_fd(&self) -> i32 {
        self.outgoing.as_ref().map_or(-1, |w| w.file.as_raw_fd())
    }
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.outgoing.as_ref().map(|o| o.expires).or_else(|| {
            self.saved
                .as_ref()
                .filter(|s| s.read.is_some())
                .map(|s| s.expires)
        })
    }
    pub(super) fn dispatch(&mut self, dh: &DisplayHandle, seat: &Seat<App>) {
        let Some(s) = &mut self.saved else { return };
        if let Some(owner) = s.owner.clone() {
            if (!s.started || s.read.is_some())
                && (Instant::now() >= s.expires || s.receive(seat).is_err())
            {
                self.saved = None;
                return;
            }
            if s.read.is_none() && dh.backend_handle().get_client_data(owner).is_err() {
                if s.bytes.is_empty() {
                    self.saved = None;
                    return;
                }
                s.owner = None;
                set_data_device_selection(dh, seat, vec![s.mime.clone()], ());
            }
        }
        if let Some(out) = &mut self.outgoing {
            if Instant::now() >= out.expires {
                self.outgoing = None;
                return;
            }
            match out.file.write(&s.bytes[out.sent..]) {
                Ok(0) => self.outgoing = None,
                Ok(n) => {
                    out.sent += n;
                    if out.sent == s.bytes.len() {
                        self.outgoing = None
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(_) => self.outgoing = None,
            }
        }
    }
}

#[test]
fn contextual_editing() {
    let cmd = ModifiersState {
        logo: true,
        ..Default::default()
    };
    let term = role("[Desktop Entry]\nCategories=System;TerminalEmulator;");
    assert_eq!(term, Role::Terminal);
    assert!(translate(term, KEY_v, cmd));
    assert!(!translate(term, KEY_x, cmd));
    assert!(translate(Role::Desktop, KEY_x, cmd));
    for category in ["Game", "RemoteAccess", "Virtualization", "Emulator"] {
        assert!(!translate(
            role(&format!("[Desktop Entry]\nCategories={category};")),
            KEY_v,
            cmd
        ));
    }
    for mods in [
        ModifiersState { ctrl: true, ..cmd },
        ModifiersState { alt: true, ..cmd },
        ModifiersState { shift: true, ..cmd },
        ModifiersState {
            iso_level3_shift: true,
            ..cmd
        },
        ModifiersState {
            ctrl: true,
            ..Default::default()
        },
    ] {
        assert!(!translate(Role::Desktop, KEY_c, mods));
    }
    assert_eq!(
        fallback(&["text/plain".into(), "x-kde-passwordManagerHint".into()]),
        None
    );
    assert_eq!(
        fallback(&["image/png".into()]).as_deref(),
        Some("image/png")
    );
}
