//! Session-local screen saver. The independent power and password timers always win.
use super::*;
use crate::saver_rules::SaverRules;

pub(super) struct Saver {
    pub prefs: SaverRules,
    reduced: bool,
    blocked: bool,
    next: Option<Instant>,
    run: Option<Run>,
    pub failed: bool,
}
#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub level: f32,
    pub seconds: f64,
    pub seed: [u32; 4],
    pub returning: bool,
}
struct Run {
    started: Instant,
    exit: Option<(Instant, f32)>,
    seed: [u32; 4],
    preview: bool,
    battery: bool,
    power_check: Instant,
}
impl Run {
    fn level(&self, now: Instant) -> f32 {
        match self.exit {
            Some((at, level)) => (level - now.duration_since(at).as_secs_f32() / 0.95).max(0.),
            None => (now.duration_since(self.started).as_secs_f32() / 3.).min(1.),
        }
    }
}
impl Saver {
    pub fn new() -> Self {
        Self {
            blocked: false,
            prefs: SaverRules::load(),
            reduced: SaverRules::reduced(),
            next: Some(Instant::now()),
            run: None,
            failed: false,
        }
    }
    pub fn wake(&self) -> Option<Instant> {
        self.next
    }
    pub fn reload(&mut self) {
        self.prefs = SaverRules::load();
        self.reduced = SaverRules::reduced();
        self.next = Some(Instant::now());
    }
    pub fn sample(&self, now: Instant) -> Option<Sample> {
        let r = self.run.as_ref()?;
        Some(Sample {
            level: r.level(now),
            seconds: now.duration_since(r.started).as_secs_f64() * f64::from(self.prefs.speed)
                / 100.,
            seed: r.seed,
            returning: r.exit.is_some(),
        })
    }
    pub fn dismiss(&mut self, now: Instant) -> bool {
        let Some(r) = self.run.as_mut() else {
            return false;
        };
        if r.exit.is_none() {
            r.exit = Some((now, r.level(now)));
            self.next = Some(now);
        }
        true
    }
    fn start(&mut self, now: Instant, preview: bool, battery: bool) {
        use std::io::Read;
        let mut seed = [0u8; 16];
        if let Err(e) =
            std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut seed))
        {
            eprintln!("Screen saver seed unavailable: {e}");
            self.failed = true;
            return;
        }
        self.run = Some(Run {
            started: now,
            exit: None,
            seed: std::array::from_fn(|i| {
                u32::from_le_bytes(seed[4 * i..4 * i + 4].try_into().unwrap())
            }),
            preview,
            battery,
            power_check: now + Duration::from_secs(5),
        });
        self.next = Some(now);
    }
    pub fn preview(&mut self) {
        self.reload();
        if !self.failed && !self.reduced {
            self.start(Instant::now(), true, idle::on_battery())
        }
    }
    pub fn recheck(&mut self) {
        if self.prefs.enabled || self.run.is_some() {
            self.next = Some(Instant::now())
        }
    }
    pub fn tick(&mut self, now: Instant, last: Instant, blocked: bool, inhibited: bool) -> bool {
        if self.blocked && !blocked {
            self.next = Some(now)
        }
        self.blocked = blocked;
        if blocked || self.reduced || self.failed {
            self.next = None;
            return self.run.take().is_some();
        }
        if self.next.is_none_or(|at| at > now) {
            return false;
        }
        let mut redraw = false;
        if let Some(r) = self.run.as_mut() {
            if now >= r.power_check {
                r.battery = idle::on_battery();
                r.power_check = now + Duration::from_secs(5);
            }
            if r.exit.is_some() && r.level(now) <= 0.
                || !r.preview
                    && (inhibited || !self.prefs.enabled || (r.battery && !self.prefs.battery))
            {
                self.run = None;
                redraw = true;
            } else {
                self.next = Some(
                    now + Duration::from_nanos(if r.battery { 50_000_000 } else { 33_333_333 }),
                );
                return true;
            }
        }
        self.next = None;
        if self.prefs.enabled && !inhibited {
            let at = last + Duration::from_secs(u64::from(self.prefs.minutes) * 60);
            if at > now {
                self.next = Some(at)
            } else {
                let battery = idle::on_battery();
                if battery && !self.prefs.battery {
                    self.next = Some(now + Duration::from_secs(60))
                } else {
                    self.start(now, false, battery);
                    redraw = true
                }
            }
        }
        redraw
    }
}
#[test]
fn saver_deadlines_and_return() {
    let mut s = Saver::new();
    s.reduced = false;
    s.prefs = SaverRules {
        enabled: true,
        battery: true,
        ..Default::default()
    };
    let at = Instant::now();
    let due = at + Duration::from_secs(60);
    assert!(!s.tick(at, at, false, false));
    assert_eq!(s.wake(), Some(due));
    assert!(!s.tick(due, at, false, true));
    assert_eq!(s.wake(), None);
    s.recheck();
    assert!(s.tick(due, at, false, false));
    let exit = due + Duration::from_secs(4);
    assert_eq!(s.sample(exit).unwrap().level, 1.);
    assert!(s.dismiss(exit));
    assert!(s.sample(exit + Duration::from_millis(500)).unwrap().level < 0.5);
    assert!(s.tick(exit + Duration::from_secs(1), exit, false, false));
    assert!(s.sample(exit).is_none());
    assert_eq!(s.wake(), Some(exit + Duration::from_secs(60)));
    s.start(exit, true, false);
    assert!(s.tick(exit, exit, true, false));
    assert!(s.sample(exit).is_none());
    assert!(s.wake().is_none());
}
