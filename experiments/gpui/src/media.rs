//! Short-lived work only. The panel owns audio, backlight and feedback.
use super::*;
use status::Sound;
use std::{collections::VecDeque, fs, path::Path};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Display,
    Keyboard,
    Volume,
    Muted,
}

#[derive(Default)]
pub struct Controls {
    pub hud: Option<(Kind, u8)>,
    dismiss: Option<Task<()>>,
    queue: VecDeque<Action>,
    running: bool,
}

enum Action {
    Slider(Sound),
    Sound(i8), // Zero toggles mute.
    Light(Kind, i8),
}

fn step(value: u32, max: u32, delta: i8, screen: bool) -> u32 {
    let unit = max.div_ceil(16);
    let min = if screen { max.div_ceil(50) } else { 0 };
    value
        .saturating_add_signed(i32::from(delta) * unit as i32)
        .clamp(min, max)
}

fn light(root: &Path, kind: Kind, delta: i8) -> Option<u8> {
    let screen = kind == Kind::Display;
    let class = if screen { "backlight" } else { "leds" };
    let dir = fs::read_dir(root.join(class))
        .ok()?
        .flatten()
        .filter(|e| {
            screen
                || e.file_name()
                    .as_encoded_bytes()
                    .ends_with(b"::kbd_backlight")
        })
        .min_by_key(|e| e.file_name())?
        .path();
    let read = |file| {
        fs::read_to_string(dir.join(file))
            .ok()?
            .trim()
            .parse::<u32>()
            .ok()
    };
    let max = read("max_brightness").filter(|m| *m > 0)?;
    let old = read("brightness")?;
    let next = step(old, max, delta, screen);
    if next != old && fs::write(dir.join("brightness"), next.to_string()).is_err() {
        // Optional seat broker on systems with root-owned sysfs controls.
        Command::new("gdbus")
            .args([
                "call",
                "--system",
                "--timeout",
                "1",
                "--dest",
                "org.freedesktop.login1",
                "--object-path",
                "/org/freedesktop/login1/session/self",
                "--method",
                "org.freedesktop.login1.Session.SetBrightness",
                class,
                dir.file_name()?.to_str()?,
                &next.to_string(),
            ])
            .status()
            .ok()?
            .success()
            .then_some(())?;
    }
    Some(((u64::from(next) * 100 + u64::from(max) / 2) / u64::from(max)) as u8)
}

impl Action {
    fn apply(self) -> Option<(Kind, u8)> {
        let sound = match self {
            Self::Light(kind, delta) => {
                return Some((kind, light(Path::new("/sys/class"), kind, delta)?));
            }
            Self::Slider(sound) => {
                sound.write(true, true)?;
                return None;
            }
            Self::Sound(delta) => {
                let mut s = Sound::read()?;
                let muted = s.muted;
                if delta == 0 {
                    s.muted = !muted;
                } else {
                    s.level = step(s.level.into(), 100, delta, false) as u8;
                    s.muted = false;
                }
                s.write(delta != 0, muted != s.muted)?;
                s
            }
        };
        Some((
            if sound.muted {
                Kind::Muted
            } else {
                Kind::Volume
            },
            sound.level,
        ))
    }
}

impl Desk {
    pub(super) fn media_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let action = match key {
            "brightness-up" => Action::Light(Kind::Display, 1),
            "brightness-down" => Action::Light(Kind::Display, -1),
            "keyboard-up" => Action::Light(Kind::Keyboard, 1),
            "keyboard-down" => Action::Light(Kind::Keyboard, -1),
            "volume-up" => Action::Sound(1),
            "volume-down" => Action::Sound(-1),
            "mute" => Action::Sound(0),
            _ => return,
        };
        self.enqueue(action, cx);
    }

    pub(super) fn apply_sound(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.sound.clone() {
            if matches!(self.media.queue.back(), Some(Action::Slider(_))) {
                self.media.queue.pop_back();
            }
            self.enqueue(Action::Slider(s), cx);
        }
    }

    fn enqueue(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.media.queue.len() >= 8 {
            if !matches!(action, Action::Slider(_)) {
                return;
            }
            self.media.queue.pop_back();
        }
        self.media.queue.push_back(action);
        if std::mem::replace(&mut self.media.running, true) {
            return;
        }
        cx.spawn(async move |desk, cx| {
            loop {
                let next = desk.update(cx, |d, _| {
                    let action = d.media.queue.pop_front();
                    d.media.running = action.is_some();
                    action
                });
                let Ok(Some(action)) = next else { return };
                let Some((kind, level)) = cx
                    .background_executor()
                    .spawn(async move { action.apply() })
                    .await
                else {
                    continue;
                };
                let _ = desk.update(cx, |d, cx| {
                    if matches!(kind, Kind::Muted | Kind::Volume) {
                        if d.media.queue.iter().any(|a| matches!(a, Action::Slider(_))) {
                            return;
                        }
                        d.sound = Some(Sound {
                            level,
                            muted: kind == Kind::Muted,
                        });
                    }
                    d.media.hud = Some((kind, level));
                    d.media.dismiss = Some(cx.spawn(async move |desk, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(1200))
                            .await;
                        let _ = desk.update(cx, |d, cx| {
                            d.media.hud = None;
                            cx.notify();
                        });
                    }));
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{fs, light, step, Kind};
    #[test]
    fn light_limits_and_device_selection() {
        assert_eq!(step(0, 1388, -1, true), 28);
        assert_eq!(step(254, 255, 1, false), 255);
        let root = std::env::temp_dir().join(format!("luma-lights-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for device in [
            "leds/smc::kbd_backlight",
            "leds/input::capslock",
            "backlight/intel_backlight",
        ] {
            let dir = root.join(device);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("brightness"), "0").unwrap();
            fs::write(dir.join("max_brightness"), "255").unwrap();
        }
        assert_eq!(light(&root, Kind::Keyboard, 1), Some(6));
        assert_eq!(
            fs::read_to_string(root.join("leds/input::capslock/brightness")).unwrap(),
            "0"
        );
        assert_eq!(light(&root, Kind::Keyboard, -1), Some(0));
        assert_eq!(light(&root, Kind::Display, 1), Some(6));
        fs::remove_dir_all(root).unwrap();
    }
}
