//! Turns the displays off when nobody uses the computer, and locks when someone returns later.
//! One timer waits for the earliest moment, so input only notes the time.
use super::*;
use lock_rules::Rules;
use smithay::wayland::idle_inhibit::IdleInhibitHandler;
const MINUTE: Duration = Duration::from_secs(60);

pub(super) struct Idle {
    rules: Rules,
    last: Instant,
    /// None without displays of our own or without limits.
    check: Option<Instant>,
    dark: Option<Instant>,
    /// Surfaces that play video or present.
    awake: Vec<WlSurface>,
    /// The key that turned the displays on. Its release does not reach anyone either.
    dropped: Option<u32>,
}
impl Idle {
    pub fn new(direct: bool) -> Self {
        let now = Instant::now();
        Self {
            rules: Rules::load(),
            last: now,
            check: direct.then_some(now),
            dark: None,
            awake: vec![],
            dropped: None,
        }
    }
    pub fn dark(&self) -> bool {
        self.dark.is_some()
    }
    pub fn wake(&self) -> Option<Instant> {
        self.check.filter(|_| self.dark.is_none())
    }
    /// The next moment to look, or none once the displays must be off.
    fn next(&self, now: Instant, battery: bool) -> Option<Instant> {
        let limit = |minutes: u32| (minutes > 0).then(|| self.last + MINUTE * minutes);
        let (a, b) = (limit(self.rules.battery), limit(self.rules.adapter));
        let (limit, other) = if battery { (a, b) } else { (b, a) };
        if limit.is_some_and(|t| now >= t) {
            return None;
        }
        // The charger may come or go meanwhile.
        let other = other.map(|t| t.max(now + MINUTE));
        limit.into_iter().chain(other).min().or(Some(now + MINUTE * 60))
    }
}
fn on_battery() -> bool {
    let read = |path: PathBuf, name| std::fs::read_to_string(path.join(name)).unwrap_or_default();
    let (mut battery, mut charger) = (false, false);
    for entry in std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten() {
        match read(entry.path(), "type").trim() {
            "Battery" => battery |= read(entry.path(), "scope").trim() != "Device",
            "Mains" | "USB" => charger |= read(entry.path(), "online").trim() == "1",
            _ => (),
        }
    }
    battery && !charger
}
impl App {
    /// Notes that someone is there. Returns whether that only turned the displays on.
    pub(super) fn activity(&mut self, time: u32) -> bool {
        let now = Instant::now();
        self.idle.last = now;
        let Some(since) = self.idle.dark.take() else {
            return false;
        };
        let wait = self.idle.rules.password.map(u64::from).map(Duration::from_secs);
        if wait.is_some_and(|w| now >= since + w) && !input::greeter() {
            self.lock_screen(time);
        }
        self.idle.check = Some(now);
        self.dirty = true;
        true
    }
    /// The same for a key. Both halves of the one that turns the displays on are dropped.
    pub(super) fn key_activity(&mut self, code: u32, pressed: bool, time: u32) -> bool {
        if !pressed && self.idle.dropped == Some(code) {
            self.idle.dropped = None;
            return true;
        }
        let drop = self.activity(time);
        if drop && pressed {
            self.idle.dropped = Some(code);
        }
        drop
    }
    pub(super) fn check_idle(&mut self, away: bool) {
        let now = Instant::now();
        if self.idle.wake().is_none_or(|t| now < t) {
            return;
        }
        self.idle.awake.retain(|s| s.is_alive());
        if away || !self.idle.awake.is_empty() {
            self.idle.last = now;
        }
        match self.idle.next(now, on_battery()) {
            Some(t) => self.idle.check = Some(t),
            None => self.idle.dark = Some(now),
        }
    }
    pub(super) fn reload_rules(&mut self) {
        self.idle.rules = Rules::load();
        self.idle.check = self.idle.check.map(|_| Instant::now());
    }
}
impl IdleInhibitHandler for App {
    fn inhibit(&mut self, surface: WlSurface) {
        self.idle.awake.push(surface);
    }
    fn uninhibit(&mut self, surface: WlSurface) {
        if let Some(i) = self.idle.awake.iter().position(|s| *s == surface) {
            self.idle.awake.swap_remove(i);
        }
        self.idle.last = Instant::now();
    }
}
smithay::delegate_idle_inhibit!(App);

#[test]
fn waits_for_the_limit_of_the_power_source() {
    let mut idle = Idle::new(true);
    let at = |m| idle.last + MINUTE * m;
    let (two, three, ten) = (at(2), at(3), at(10));
    assert_eq!(idle.next(idle.last, true), Some(two));
    assert_eq!(idle.next(two, true), None);
    // On the charger, look again each minute in case it is unplugged.
    assert_eq!(idle.next(two, false), Some(three));
    assert_eq!(idle.next(ten, false), None);
    idle.rules.adapter = 0;
    assert!(idle.next(ten, false).is_some());
    idle.rules.battery = 0;
    assert!(idle.next(ten, true).is_some());
}
