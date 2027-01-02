//! Lab-only notifications. No polling and no input events on this channel.
use super::*;
use std::{
    future::poll_fn,
    os::unix::net::UnixDatagram,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{TryRecvError, sync_channel},
    },
    task::{Poll, Waker},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Role {
    Combined,
    Panel,
    Notes,
}

pub fn listen(role: Role, cx: &mut Context<Desk>) {
    let name = if role == Role::Panel {
        "luma-panel"
    } else {
        "luma-notes"
    };
    let path = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap()).join(name);
    // Direct launches can follow a crash without going through session.sh.
    // Only remove a dead socket after the Notes owner election.
    if role == Role::Notes
        && let Ok(check) = UnixDatagram::unbound()
        && check
            .connect(&path)
            .is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused)
        && std::fs::symlink_metadata(&path).is_ok_and(|m| {
            use std::os::unix::fs::FileTypeExt;
            m.file_type().is_socket()
        })
    {
        let _ = std::fs::remove_file(&path);
    }
    let socket = match UnixDatagram::bind(path) {
        Ok(socket) => socket,
        Err(e) if role == Role::Notes => {
            eprintln!("Notes session control unavailable: {e}");
            return;
        }
        Err(e) => panic!("bind private session endpoint: {e}"),
    };
    listen_on(socket, cx, Desk::receive);
    if role == Role::Panel {
        window_command("status", "");
    }
}

pub fn listen_on<T: 'static>(
    socket: UnixDatagram,
    cx: &mut Context<T>,
    receive: fn(&mut T, &str, &mut Context<T>),
) {
    let (send, recv) = sync_channel(16);
    let wake = Arc::new(Mutex::new(None::<Waker>));
    let signal = wake.clone();
    std::thread::spawn(move || {
        let mut bytes = [0; 8192];
        while let Ok(n) = socket.recv(&mut bytes) {
            if send.send((bytes, n)).is_err() {
                break;
            }
            if let Some(w) = signal.lock().unwrap().take() {
                w.wake();
            }
        }
    });
    let owner = cx.entity();
    cx.spawn(async move |_, cx| {
        while let Some((bytes, n)) = poll_fn(|task| {
            let mut guard = wake.lock().unwrap();
            match recv.try_recv() {
                Ok(msg) => Poll::Ready(Some(msg)),
                Err(TryRecvError::Disconnected) => Poll::Ready(None),
                Err(TryRecvError::Empty) => {
                    *guard = Some(task.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await
        {
            let Ok(msg) = std::str::from_utf8(&bytes[..n]) else {
                continue;
            };
            owner.update(cx, |d, cx| receive(d, msg, cx));
        }
    })
    .detach();
}
impl Desk {
    fn receive(&mut self, msg: &str, cx: &mut Context<Self>) {
        if self.role == Role::Notes {
            if msg == "preferences" {
                self.prefs = settings::Preferences::load();
                cx.notify();
                return;
            }
            let act = match msg {
                "new" => Action::New,
                "read" => Action::Read,
                "show" => Action::Show,
                "sidebar" => Action::Sidebar,
                _ => return,
            };
            self.action(act, cx);
            return;
        }
        match msg {
            key if key.starts_with("media ") => return self.media_key(&key[6..], cx),
            drop if drop.starts_with("pin ") => {
                if let Err(e) = self.running.pin(&drop[4..], cx) {
                    eprintln!("Dock pins: {e}");
                }
            }
            drop if drop.starts_with("place ") => {
                return crate::finder::desktop::place(drop[6..].into(), cx);
            }
            "dock-show" => self.dock_visible = true,
            "dock-hide" => self.dock_visible = false,
            "glass-on" => self.glass = true,
            "glass-off" => self.glass = false,
            "dismiss" => self.menu = None,
            msg if msg.starts_with("menu-key ") => return self.search_key(&msg[9..], cx),
            msg if msg.starts_with("menu ") => {
                return self.external_menu(appmenu::Source::parse(&msg[5..]), cx);
            }
            "network-changed" => Self::refresh_network(cx),
            "network-connected" | "network-failed" => {
                self.center.post(
                    &ui().network,
                    if msg == "network-connected" {
                        &ui().connected
                    } else {
                        &ui().net_error
                    },
                    self.menu == Some(notifications::MENU),
                );
                Self::refresh_network(cx)
            }
            "preferences" => {
                self.prefs = settings::Preferences::load();
                self.light = status::light_text();
                if self.role == Role::Panel {
                    self.people = switch::people();
                }
            }
            // The lock screen cannot start programs by itself.
            "switch-user" => Self::switch_user(None, cx),
            "launch-settings" => Self::launch_native("--settings", cx),
            "launch-network" => Self::launch_native("--settings-network", cx),
            "cancel-cycle" => self.cycle = None,
            msg if msg.starts_with("cycle ") => {
                if let Some((n, apps)) = msg[6..].split_once(' ') {
                    self.cycle = n
                        .parse::<usize>()
                        .ok()
                        .filter(|&i| i < apps.len() && apps.is_ascii())
                        .map(|i| (i, apps.to_owned()));
                    self.menu = None;
                }
            }
            "launch-calculator" => Self::launch_calculator(cx),
            "launch-applications" => Self::launch_native("--applications", cx),
            "launch-search" => Self::launch_native("--search", cx),
            "launch-finder" => Self::launch_native("--finder", cx),
            "launch-terminal" => Self::launch_terminal(cx),
            _ => {
                let mut parts = msg.split_whitespace();
                if parts.next() != Some("state") {
                    return;
                }
                let (Some(index), Some(total)) = (
                    parts.next().and_then(|v| v.parse::<usize>().ok()),
                    parts.next().and_then(|v| v.parse::<usize>().ok()),
                ) else {
                    return;
                };
                if !(1..=6).contains(&total) || !(1..=total).contains(&index) {
                    return;
                }
                let app = parts.next();
                let active = app == Some("notes");
                let name = app.unwrap_or_default();
                let opened = parts.next().unwrap_or_default().trim_start_matches('-');
                let front = parts.next().unwrap_or("-");
                let ids: Vec<String> = parts
                    .filter(|id| dock_layout::valid_id(id))
                    .take(dock_layout::MAX_ITEMS)
                    .map(str::to_owned)
                    .collect();
                let mut opened = opened.to_owned();
                if ids.iter().any(|id| id == CALCULATOR_ID) && !opened.contains('C') {
                    opened.push('C');
                }
                let changed = self.running.update(front, ids, &opened, cx);
                if (self.current, self.total, self.active, self.app.as_str())
                    == (index, total, active, name)
                    && !changed
                    && self.opened == opened
                    && self.menu.is_none()
                {
                    return;
                }
                self.opened = opened;
                self.active = active;
                self.app = name.to_owned();
                self.menu = None;
                self.current = index;
                self.total = total;
            }
        }
        cx.notify();
    }
    pub fn panel_action(&self, act: Action) -> bool {
        if self.role != Role::Panel {
            return false;
        }
        if self.running.front != "-" && !self.running.front.is_empty() {
            let op = match act {
                Action::Hide => Some("minimize"),
                Action::Full => Some("fullscreen"),
                Action::Close => Some("close"),
                _ => None,
            };
            if let Some(op) = op {
                window_command(&format!("focused {op} {}", self.running.front), "");
                return true;
            }
        }
        let verb = match act {
            Action::New => "new",
            Action::Show => "show",
            Action::Read => "read",
            Action::Sidebar => "sidebar",
            Action::Calculator if self.running.has(CALCULATOR_ID) => {
                window_command("activate org.luma.Calculator", "");
                return true;
            }
            Action::Calculator => "calculator",
            Action::Finder => "finder",
            Action::Terminal => "terminal",
            _ => return false,
        };
        window_command(verb, "");
        true
    }
}
pub fn switcher(selected: usize, apps: &str) -> Div {
    let mut strip = row()
        .p(px(13.))
        .gap(px(6.))
        .rounded(px(28.))
        .bg(rgba(0xfaf9fff5))
        .border_1()
        .border_color(white())
        .shadow_lg();
    for (i, code) in apps.chars().enumerate() {
        let label = dock::label(code);
        strip = strip.child(
            div()
                .w(px(118.))
                .py(px(11.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .rounded(px(20.))
                .when(i == selected, |v| v.bg(rgba(0x27224024)))
                .child(dock::icon_for(code, 66.))
                .child(div().text_size(px(13.)).child(label)),
        );
    }
    row()
        .absolute()
        .bottom(px(15.))
        .w_full()
        .justify_center()
        .child(strip)
}
