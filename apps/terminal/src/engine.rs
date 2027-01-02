//! Own one PTY for each terminal. Never run commands through an intermediary shell.
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::{io::Read, sync::Arc};
use wezterm_term::{KeyCode, KeyModifiers, Terminal, TerminalSize};

pub const CELL: f32 = 9.;
pub const LINE: f32 = 19.;
pub const PAD: f32 = 12.;
pub const TOP: f32 = 52.;

use crate::profiles::Profile;
pub fn geometry(width: f32, height: f32) -> TerminalSize {
    let cols = ((width - 2. * PAD) / CELL).clamp(2., 512.) as usize;
    let rows = ((height - TOP - 2. * PAD) / LINE).clamp(1., 256.) as usize;
    TerminalSize {
        cols,
        rows,
        pixel_width: cols * CELL as usize,
        pixel_height: rows * LINE as usize,
        dpi: 96,
    }
}
fn dimensions(s: TerminalSize) -> PtySize {
    PtySize {
        rows: s.rows as _,
        cols: s.cols as _,
        pixel_width: s.pixel_width as _,
        pixel_height: s.pixel_height as _,
    }
}
fn model(size: TerminalSize, writer: Box<dyn std::io::Write + Send>) -> Terminal {
    Terminal::new(
        size,
        Arc::new(Profile::default()),
        "Luma Terminal",
        env!("CARGO_PKG_VERSION"),
        writer,
    )
}
pub struct Session {
    pub term: Terminal,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    direct: bool,
}
impl Session {
    pub fn open(
        size: TerminalSize,
        argv: Vec<std::ffi::OsString>,
    ) -> Result<(Self, Box<dyn Read + Send>), Box<dyn std::error::Error>> {
        let pair = native_pty_system().openpty(dimensions(size))?;
        let reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let direct = !argv.is_empty();
        let mut command = if direct {
            CommandBuilder::from_argv(argv)
        } else {
            CommandBuilder::new_default_prog()
        };
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        command.env("TERM_PROGRAM", "Luma");
        if let Some(home) = std::env::var_os("HOME") {
            command.cwd(home);
        }
        let child = pair.slave.spawn_command(command)?;
        Ok((
            Self {
                term: model(size, writer),
                master: pair.master,
                child,
                direct,
            },
            reader,
        ))
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    pub fn exit_watch(&self) -> std::io::Result<exit_watch::Watch> {
        exit_watch::Watch::new(self.master.as_ref(), self.child.as_ref())
    }
    pub fn busy(&self) -> bool {
        if self.direct {
            return true;
        }
        #[cfg(unix)]
        if let (Some(group), Some(pid)) =
            (self.master.process_group_leader(), self.child.process_id())
        {
            return group as u32 != pid;
        }
        true
    }
    pub fn resize(&mut self, s: TerminalSize) {
        let old = self.term.get_size();
        if (s.cols, s.rows) != (old.cols, old.rows) && self.master.resize(dimensions(s)).is_ok() {
            self.term.resize(s);
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub fn key(k: &gpui::Keystroke) -> Option<(KeyCode, KeyModifiers)> {
    use KeyCode::*;
    let m = k.modifiers;
    if m.platform {
        return None;
    }
    let mut mods = KeyModifiers::empty();
    if m.control {
        mods |= KeyModifiers::CTRL;
    }
    if m.alt {
        mods |= KeyModifiers::ALT;
    }
    if m.shift {
        mods |= KeyModifiers::SHIFT;
    }
    let code = match k.key.as_str() {
        "enter" | "return" => Enter,
        "backspace" => Backspace,
        "escape" => Escape,
        "tab" => Tab,
        "space" => Char(' '),
        "up" => UpArrow,
        "down" => DownArrow,
        "left" => LeftArrow,
        "right" => RightArrow,
        "delete" => Delete,
        "home" => Home,
        "end" => End,
        "pageup" => PageUp,
        "pagedown" => PageDown,
        "insert" => Insert,
        name if name.starts_with('f') && name.len() > 1 => {
            let n = name[1..].parse::<u8>().ok()?;
            if !(1..=24).contains(&n) {
                return None;
            }
            Function(n)
        }
        _ => {
            let text = if m.control {
                &k.key
            } else if m.alt {
                k.key_char.as_ref().unwrap_or(&k.key)
            } else {
                // During composition GPUI can report the physical key name
                // before it has committed any text (e.g. the LATAM acute key).
                k.key_char.as_ref()?
            };
            let mut chars = text.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            Char(c)
        }
    };
    Some((code, mods))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dead_key_waits_for_committed_text() {
        let mut k = gpui::Keystroke::parse("a").unwrap();
        k.key = "[".into();
        k.key_char = None;
        assert_eq!(key(&k), None);
        for c in ['á', 'É', 'ü', 'ñ'] {
            k.key_char = Some(c.to_string());
            assert_eq!(key(&k), Some((KeyCode::Char(c), KeyModifiers::empty())));
        }
    }
    #[test]
    fn viewport() {
        let s = geometry(744., 532.);
        assert_eq!((s.cols, s.rows), (80, 24));
        assert_eq!(dimensions(s).pixel_height, 456);
        assert_eq!(geometry(0., 0.).rows, 1);
    }
    #[test]
    fn command_never_reaches_shell() {
        for c in ["c", "v", "w", "q"] {
            let mut k = gpui::Keystroke::parse(c).unwrap();
            k.modifiers.platform = true;
            assert!(key(&k).is_none());
            assert!(luma_ui::CommandAction::resolve(&k).is_some());
            k.modifiers.shift = true;
            assert!(luma_ui::CommandAction::resolve(&k).is_none());
        }
        for c in ['c', 'd', 'z', 'l'] {
            let mut k = gpui::Keystroke::parse("ctrl-c").unwrap();
            k.key = c.to_string();
            assert_eq!(key(&k), Some((KeyCode::Char(c), KeyModifiers::CTRL)));
        }
    }
    #[test]
    fn image_survives_split_osc() {
        let mut term = model(geometry(744., 532.), Box::new(std::io::sink()));
        // 1 x 1 PNG encoded as a file transfer, split like real PTY reads.
        term.advance_bytes(b"\x1b]1337;File=inline=1;width=2;height=1:");
        term.advance_bytes(b"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=\x07");
        let lines = term.screen().lines_in_phys_range(0..1);
        let first = lines[0].visible_cells().next().unwrap();
        let images = first.attrs().images().unwrap();
        assert_eq!(images[0].image_data().data().dimensions().unwrap(), (1, 1));
    }

    #[test]
    fn split_escape_and_utf8() {
        let mut t = model(geometry(744., 532.), Box::new(std::io::sink()));
        for b in "\x1b[31mEspañol\x1b[0m".as_bytes() {
            t.advance_bytes([*b]);
        }
        assert!(
            t.screen().lines_in_phys_range(0..1)[0]
                .as_str()
                .starts_with("Español")
        );
    }

    #[test]
    fn wrapped_history_and_alternate_screen() {
        let mut t = model(geometry(744., 532.), Box::new(std::io::sink()));
        let mut grid = crate::grid::Grid::default();
        for i in 0..2100 {
            t.advance_bytes(format!("line {i}\r\n").as_bytes());
        }
        for query in ["line 2099", "line 500"] {
            assert!(grid.find(&t, query, false));
            assert_eq!(grid.selected(&t).as_deref(), Some(query));
        }
        t.advance_bytes(b"\x1b[?1049h\x1b[H");
        for _ in 0..73 {
            t.advance_bytes(b"alternate\r\n");
        }
        assert!(grid.find(&t, "alternate", false));
        assert!(grid.find(&t, "alternate", true));
        assert_eq!(grid.selected(&t).as_deref(), Some("alternate"));
        t.advance_bytes(b"\x1b[?1049l");
        assert!(grid.find(&t, "line 2099", false));
    }
    #[test]
    fn function_keys() {
        for i in 1..=12 {
            let mut k = gpui::Keystroke::parse("f1").unwrap();
            k.key = format!("f{i}");
            assert_eq!(key(&k), Some((KeyCode::Function(i), KeyModifiers::empty())));
        }
    }
}

// A descendant can inherit the slave PTY after the login shell exits.
// Observe both descriptors on the existing reader thread, without a timer.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod exit_watch;
