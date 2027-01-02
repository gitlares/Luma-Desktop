//! Handle only multimedia events. The keyboard driver owns Fn translation.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Keys {
    held: u16,
    repeat: Option<(u32, Instant)>,
}

// Linux input event codes, panel actions and repeat policy.
const KEYS: &[(u32, &str, bool)] = &[
    (224, "media brightness-down", true),
    (225, "media brightness-up", true),
    (229, "media keyboard-down", true),
    (230, "media keyboard-up", true),
    (113, "media mute", false),
    (114, "media volume-down", true),
    (115, "media volume-up", true),
];

impl Keys {
    // None passes through to XKB. Some(None) consumes a release or duplicate.
    pub fn event(&mut self, key: u32, pressed: bool, now: Instant) -> Option<Option<&'static str>> {
        let index = KEYS.iter().position(|k| k.0 == key)?;
        let mask = 1 << index;
        if !pressed {
            self.held &= !mask;
            if self.repeat.is_some_and(|r| r.0 == key) {
                self.repeat = None;
            }
            return Some(None);
        }
        if self.held & mask != 0 {
            return Some(None);
        }
        self.held |= mask;
        let (_, message, repeat) = KEYS[index];
        self.repeat = repeat.then(|| (key, now + Duration::from_millis(350)));
        Some(Some(message))
    }

    pub fn wake(&self) -> Option<Instant> {
        self.repeat.map(|r| r.1)
    }

    pub fn tick(&mut self, now: Instant) -> Option<&'static str> {
        let (key, deadline) = self.repeat.as_mut()?;
        if now < *deadline {
            return None;
        }
        *deadline = now + Duration::from_millis(75);
        Some(KEYS.iter().find(|k| k.0 == *key)?.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_row_passes_through() {
        let mut keys = Keys::default();
        for key in (59..=68).chain([87, 88]) {
            for pressed in [true, false] {
                assert_eq!(keys.event(key, pressed, Instant::now()), None);
            }
        }
    }

    #[test]
    fn repeat_only_while_held_without_catch_up() {
        let mut keys = Keys::default();
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        for &(code, message, repeat) in KEYS {
            assert_eq!(keys.event(code, true, now), Some(Some(message)));
            assert_eq!(keys.event(code, true, now), Some(None));
            assert_eq!(keys.tick(now), None);
            assert_eq!(keys.tick(later), repeat.then_some(message));
            assert_eq!(keys.tick(later), None);
            assert_eq!(keys.event(code, false, later), Some(None));
            assert_eq!(keys.wake(), None);
        }
    }
}
