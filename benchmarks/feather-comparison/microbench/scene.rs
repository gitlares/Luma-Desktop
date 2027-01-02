//! Shared, deterministic scene description. Coordinates are logical pixels.
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Config {
    pub scene: String,
    pub w: u32,
    pub h: u32,
    pub rate: u32,
    pub count: u32,
    pub windows: u32,
    pub origin: Instant,
}
impl Config {
    pub fn read() -> Self {
        let a: Vec<_> = std::env::args().collect();
        let n = |i: usize| a[i].parse::<u32>().unwrap();
        let c = Self {
            scene: a[1].clone(),
            w: n(2),
            h: n(3),
            rate: n(4),
            count: n(5),
            windows: n(6),
            origin: Instant::now(),
        };
        assert!((1..=20).contains(&c.windows) && c.rate <= 75 && c.w <= 3840 && c.h <= 2160);
        c
    }
    pub fn tick(&self) -> u64 {
        (self.origin.elapsed().as_nanos() * self.rate as u128 / 1_000_000_000) as u64
    }
    pub fn delay(&self, tick: u64) -> Duration {
        Duration::from_nanos((tick + 1) * 1_000_000_000 / self.rate as u64)
            .saturating_sub(self.origin.elapsed())
    }
}
pub enum Op {
    Rect(i32, i32, i32, i32, u32, u8),
    Label(i32, i32, u32, String),
    Image(i32, i32, i32),
}
pub const BACK: u32 = 0xf6f8fb;
pub const INK: u32 = 0x152539;
pub fn pixels() -> Vec<u8> {
    let mut v = Vec::with_capacity(128 * 128 * 4);
    for y in 0..128u8 {
        for x in 0..128u8 {
            v.extend_from_slice(&[
                x * 2,
                y * 2,
                if (x / 16 + y / 16) % 2 == 0 { 218 } else { 108 },
                255,
            ]);
        }
    }
    v
}
pub fn ops(c: &Config, frame: u64, mut put: impl FnMut(Op)) {
    use Op::*;
    let (w, h, t) = (c.w as i32, c.h as i32, (frame % 36000) as i32);
    match c.scene.as_str() {
        "empty" => {}
        "ui" => {
            put(Rect(0, 0, 142, h, 0xdce5ee, 255));
            put(Rect(142, 0, w - 142, 60, 0xe9edf4, 255));
            for i in 0..10 {
                let x = 154 + 62 * i;
                put(Rect(
                    x,
                    11,
                    54,
                    38,
                    if i == t / 5 % 10 { 0xa5d6fc } else { 0xffffff },
                    255,
                ));
                put(Rect(x + 6, 22, 12, 12, 0x336baf, 255));
                put(Label(x + 25, 19, 14, format!("{:02}", i + 1)));
            }
            for (i, s) in ["Home", "Projects", "Images", "History"].iter().enumerate() {
                put(Label(14, 32 + i as i32 * 38, 14, s.to_string()))
            }
            for (i, s) in ["Search", "Address"].iter().enumerate() {
                let y = 100 + i as i32 * 50;
                put(Rect(174, y, 420, 34, 0xffffff, 255));
                put(Label(185, y + 6, 16, s.to_string()));
            }
        }
        "list" => {
            let shift = t * 4 % (c.count as i32 * 28 - h).max(1);
            for i in shift / 28..=((shift + h) / 28).min(c.count as i32 - 1) {
                let y = i * 28 - shift;
                if i % 2 == 0 {
                    put(Rect(0, y, w, 28, 0xe3edf7, 255));
                }
                put(Label(
                    18,
                    y + 3,
                    15,
                    format!("Project {:05}    Café, Straße, mañana — αβγ", i),
                ));
            }
        }
        "text" => {
            for i in 0..h / 36 {
                let v = if i % 4 == 0 { t } else { i };
                put(Label(
                    18,
                    36 * i + 1,
                    [12, 16, 19, 24][i as usize % 4],
                    format!("Café, año, über, Ελληνικά    {:05}", v),
                ));
            }
        }
        "damage" => put(Rect(
            0,
            0,
            w * c.count as i32 / 100,
            h,
            if t % 2 == 0 { 0x38abd2 } else { 0x3457aa },
            255,
        )),
        "anim" => {
            for i in 0..12 {
                let a = (t + i * 7) as f32 * 0.05;
                let s = 40 + (20. * a.sin()) as i32;
                put(Rect(
                    70 + i % 4 * 170 + (a.cos() * 45.) as i32,
                    60 + i / 4 * 150 + (a.sin() * 40.) as i32,
                    s,
                    s,
                    0x297ac9,
                    (160. + 90. * a.cos()) as u8,
                ));
            }
        }
        "images" => {
            for i in 0..c.count as i32 {
                let s = if c.count == 1 {
                    240
                } else {
                    76 + (12. * (t as f32 / 19.).sin()) as i32
                };
                put(Image(14 + 96 * (i % 8), 12 + 96 * (i / 8) - t % 90, s));
            }
        }
        _ => panic!("unknown scene"),
    }
}
