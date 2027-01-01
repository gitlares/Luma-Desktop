//! Menu bar status. Values change on a system event, a user action or the clock's minute.
use super::*;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Clone, PartialEq, Debug)]
pub struct Battery {
    pub level: u8,
    pub charging: bool,
    pub adapter: bool,
}
impl Battery {
    pub fn read() -> Option<Self> {
        Self::scan(Path::new("/sys/class/power_supply"))
    }
    fn scan(root: &Path) -> Option<Self> {
        let mut found: Option<Self> = None;
        let mut adapter = false;
        for entry in fs::read_dir(root).ok()?.flatten() {
            let get = |name| {
                fs::read_to_string(entry.path().join(name))
                    .ok()
                    .map(|s| s.trim().to_owned())
            };
            match get("type").as_deref() {
                Some("Mains" | "USB") => adapter |= get("online").as_deref() == Some("1"),
                // Mice and keyboards report their own batteries with a device scope.
                Some("Battery") if get("scope").as_deref() != Some("Device") => {
                    let Some(level) = get("capacity").and_then(|v| v.parse::<u8>().ok()) else {
                        continue;
                    };
                    let state = get("status").unwrap_or_default();
                    found.get_or_insert(Self {
                        level: level.min(100),
                        charging: state == "Charging",
                        adapter: matches!(state.as_str(), "Charging" | "Full" | "Not charging"),
                    });
                }
                _ => (),
            }
        }
        if let Some(b) = &mut found {
            b.adapter |= adapter;
        }
        found
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Sound {
    pub level: u8,
    pub muted: bool,
}
impl Sound {
    fn parse(text: &str) -> Option<Self> {
        let mut words = text.strip_prefix("Volume:")?.split_whitespace();
        let level: f32 = words.next()?.parse().ok()?;
        Some(Self {
            level: (level.clamp(0., 1.) * 100.).round() as u8,
            muted: words.next() == Some("[MUTED]"),
        })
    }
    fn read() -> Option<Self> {
        let out = Command::new("wpctl")
            .args(["get-volume", SINK])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| Self::parse(&String::from_utf8_lossy(&out.stdout)))?
    }
}
const SINK: &str = "@DEFAULT_AUDIO_SINK@";

fn runtime() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(Into::into)
}
const TOP: &str = "wall-top.rgba";
const ROWS: usize = 32;
fn wallpaper_width() -> Option<usize> {
    let size = std::env::var("LUMA_WALLPAPER_SIZE").ok()?;
    size.split_once('x')?.0.parse().ok()
}
/// Light text suits the wallpaper behind the menu bar. None when it cannot be sampled.
/// The launcher and Settings keep only the top rows of each rendered wallpaper.
pub fn light_text() -> Option<bool> {
    sample_rows(&runtime()?.join(TOP), wallpaper_width()?)
}
/// Keep the top rows of a wallpaper that is now on screen.
pub fn keep_top(source: &Path) -> std::io::Result<()> {
    let (Some(dir), Some(width)) = (runtime(), wallpaper_width()) else {
        return Err(std::io::ErrorKind::NotFound.into());
    };
    let mut top = vec![0; width * ROWS * 4];
    fs::File::open(source)?.read_exact(&mut top)?;
    fs::write(dir.join(TOP), top)
}
fn sample_rows(path: &Path, width: usize) -> Option<bool> {
    let mut file = fs::File::open(path).ok()?;
    let mut line = vec![0; width * 4];
    let (mut sum, mut count) = (0u64, 0u64);
    for y in [4, 16, 28] {
        file.seek(SeekFrom::Start((y * width * 4) as u64)).ok()?;
        file.read_exact(&mut line).ok()?;
        for p in line.chunks_exact(4).step_by(8) {
            sum += 2126 * p[0] as u64 + 7152 * p[1] as u64 + 722 * p[2] as u64;
            count += 10_000;
        }
    }
    Some(sum < 150 * count)
}

impl Desk {
    pub fn refresh_battery(cx: &mut Context<Self>) {
        cx.spawn(async move |desk, cx| {
            let battery = cx
                .background_executor()
                .spawn(async { Battery::read() })
                .await;
            let _ = desk.update(cx, |d, cx| {
                if d.battery != battery {
                    d.battery = battery;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub fn refresh_sound(cx: &mut Context<Self>) {
        cx.spawn(async move |desk, cx| {
            let sound = cx
                .background_executor()
                .spawn(async { Sound::read() })
                .await;
            let _ = desk.update(cx, |d, cx| {
                if d.sound != sound {
                    d.sound = sound;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    /// Apply the value on screen, one command at a time so a drag ends where it stopped.
    pub fn apply_sound(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.sound_busy, true) {
            return;
        }
        cx.spawn(async move |desk, cx| {
            let mut applied = None;
            loop {
                let next = desk.update(cx, |d, _| {
                    let next = d.sound.clone().filter(|s| applied.as_ref() != Some(s));
                    d.sound_busy = next.is_some();
                    next
                });
                let Ok(Some(sound)) = next else { return };
                applied = Some(sound.clone());
                cx.background_executor()
                    .spawn(async move {
                        let level = format!("{}%", sound.level);
                        let mute = if sound.muted { "1" } else { "0" };
                        for args in [["set-volume", SINK, &level], ["set-mute", SINK, mute]] {
                            let _ = Command::new("wpctl").args(args).status();
                        }
                    })
                    .await;
            }
        })
        .detach();
    }
}

/// Follow NetworkManager and UPower through their signals. Nothing runs between events.
#[cfg(feature = "notifications")]
pub fn watch(cx: &mut Context<Desk>) {
    use std::{future::poll_fn, pin::Pin, task::Poll};
    use zbus::{MatchRule, MessageStream, export::futures_core::Stream, message::Type};
    const NETWORK: &str = "org.freedesktop.NetworkManager";
    const POWER: &str = "org.freedesktop.UPower";
    let start = async {
        let bus = zbus::connection::Builder::system().build().await?;
        let network = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(NETWORK)
            .path("/org/freedesktop/NetworkManager")
            .interface(NETWORK)
            .member("StateChanged")
            .build()?;
        let power = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(POWER)
            .path("/org/freedesktop/UPower/devices/DisplayDevice")
            .build()?;
        let limit = std::num::NonZeroUsize::new(8);
        zbus::Result::Ok((
            MessageStream::for_match_rule(network, &bus, limit).await?,
            MessageStream::for_match_rule(power, &bus, limit).await?,
        ))
    };
    cx.spawn(async move |desk, cx| {
        let ready = cx
            .background_executor()
            .spawn(async move { zbus::block_on(start) })
            .await;
        let (mut network, mut power) = match ready {
            Ok(streams) => streams,
            Err(e) => {
                eprintln!("Luma: system status events unavailable: {e}");
                return;
            }
        };
        loop {
            let changed = poll_fn(|task| {
                if let Poll::Ready(v) = Pin::new(&mut network).poll_next(task) {
                    return Poll::Ready(v.map(|_| true));
                }
                if let Poll::Ready(v) = Pin::new(&mut power).poll_next(task) {
                    return Poll::Ready(v.map(|_| false));
                }
                Poll::Pending
            })
            .await;
            let Some(is_network) = changed else { return };
            let alive = desk.update(cx, |_, cx| {
                if is_network {
                    Desk::refresh_network(cx)
                } else {
                    Desk::refresh_battery(cx)
                }
            });
            if alive.is_err() {
                return;
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("luma-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[::core::prelude::v1::test]
    fn battery_ignores_accessories() {
        let dir = folder("power");
        let add = |name: &str, values: &[(&str, &str)]| {
            fs::create_dir(dir.join(name)).unwrap();
            for (k, v) in values {
                fs::write(dir.join(name).join(k), format!("{v}\n")).unwrap();
            }
        };
        add(
            "hid-mouse",
            &[("type", "Battery"), ("scope", "Device"), ("capacity", "9")],
        );
        assert_eq!(Battery::scan(&dir), None);
        add(
            "BAT0",
            &[
                ("type", "Battery"),
                ("capacity", "81"),
                ("status", "Discharging"),
            ],
        );
        add("ADP1", &[("type", "Mains"), ("online", "0")]);
        let battery = Battery::scan(&dir).unwrap();
        assert_eq!(
            (battery.level, battery.charging, battery.adapter),
            (81, false, false)
        );
        fs::write(dir.join("ADP1/online"), "1").unwrap();
        fs::write(dir.join("BAT0/status"), "Charging").unwrap();
        let battery = Battery::scan(&dir).unwrap();
        assert!(battery.charging && battery.adapter);
        fs::remove_dir_all(dir).unwrap();
    }
    #[::core::prelude::v1::test]
    fn volume() {
        let read = |s| Sound::parse(s).map(|v| (v.level, v.muted));
        assert_eq!(read("Volume: 0.45\n"), Some((45, false)));
        assert_eq!(read("Volume: 1.20 [MUTED]\n"), Some((100, true)));
        assert_eq!(read("Node not found"), None);
    }
    #[::core::prelude::v1::test]
    fn text_follows_wallpaper() {
        let dir = folder("tone");
        let path = dir.join("wall.rgba");
        fs::write(&path, [30, 30, 90, 255].repeat(64 * 32)).unwrap();
        assert_eq!(sample_rows(&path, 64), Some(true));
        fs::write(&path, [220, 225, 240, 255].repeat(64 * 32)).unwrap();
        assert_eq!(sample_rows(&path, 64), Some(false));
        assert_eq!(sample_rows(&path, 640), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
