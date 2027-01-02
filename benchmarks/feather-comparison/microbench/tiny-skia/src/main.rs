//! Wayland SHM experiment. Only the measured client owns its pixel storage.
#[path = "../../scene.rs"]
mod scene;
use scene::*;
use std::{collections::HashMap, fs::OpenOptions, os::fd::AsFd};
use tiny_skia::*;
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer, wl_callback, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface,
    },
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

struct Outline(PathBuilder);
impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, x: f32, y: f32, a: f32, b: f32) {
        self.0.quad_to(x, y, a, b);
    }
    fn curve_to(&mut self, x: f32, y: f32, a: f32, b: f32, c: f32, d: f32) {
        self.0.cubic_to(x, y, a, b, c, d);
    }
    fn close(&mut self) {
        self.0.close();
    }
}
fn bgra(rgb: u32, a: u8) -> Color {
    Color::from_rgba8(rgb as u8, (rgb >> 8) as u8, (rgb >> 16) as u8, a)
}
#[derive(Default)]
struct Assets {
    #[cfg(feature = "row-cache")]
    rows: HashMap<String, (Pixmap, u64)>,
    font: Option<Vec<u8>>,
    glyphs: HashMap<(char, u32), Option<Pixmap>>,
    photo: Option<Pixmap>,
}
impl Assets {
    // Only the fixed-height list in this experiment has an opaque, immutable row background.
    #[cfg(feature = "row-cache")]
    fn cached_list(&mut self, c: &Config, frame: u64, p: &mut PixmapMut) {
        let mut color = BACK;
        let stride = c.w as usize * 4;
        ops(c, frame, |op| match op {
            Op::Rect(_, _, _, _, bg, _) => color = bg,
            Op::Label(x, y, s, text) => {
                if !self.rows.contains_key(&text) {
                    let mut tile = Pixmap::new(c.w, 28).unwrap();
                    tile.fill(bgra(color, 255));
                    self.label(&mut tile.as_mut(), x, 3, s, &text);
                    self.rows.insert(text.clone(), (tile, frame));
                }
                let (tile, seen) = self.rows.get_mut(&text).unwrap();
                *seen = frame;
                let start = y - 3;
                let a = start.max(0);
                let b = (start + 28).min(c.h as i32);
                if a < b {
                    p.data_mut()[a as usize * stride..b as usize * stride].copy_from_slice(
                        &tile.data()[(a - start) as usize * stride..(b - start) as usize * stride],
                    );
                }
                color = BACK;
            }
            Op::Image(..) => unreachable!(),
        });
        self.rows.retain(|_, (_, seen)| *seen == frame);
    }

    // This scene uses monospaced precomposed characters. No general text shaping.
    fn label(&mut self, p: &mut PixmapMut, x: i32, y: i32, s: u32, text: &str) {
        let bytes = self.font.get_or_insert_with(|| {
            std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf").unwrap()
        });
        let face = ttf_parser::Face::parse(bytes, 0).unwrap();
        let factor = s as f32 / face.units_per_em() as f32;
        let advance = face
            .glyph_hor_advance(face.glyph_index('M').unwrap())
            .unwrap() as f32
            * factor;
        for (i, ch) in text.chars().enumerate() {
            let glyph = self.glyphs.entry((ch, s)).or_insert_with(|| {
                let mut builder = Outline(PathBuilder::new());
                face.outline_glyph(face.glyph_index(ch)?, &mut builder)?;
                let mut stamp = Pixmap::new(s + 4, s * 2)?;
                let mut brush = Paint::default();
                brush.set_color(bgra(INK, 255));
                stamp.fill_path(
                    &builder.0.finish()?,
                    &brush,
                    FillRule::Winding,
                    Transform::from_row(factor, 0., 0., -factor, 2., s as f32),
                    None,
                );
                Some(stamp)
            });
            if let Some(stamp) = glyph {
                p.draw_pixmap(
                    x + (i as f32 * advance).round() as i32 - 2,
                    y,
                    stamp.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
        }
    }
    fn paint(&mut self, c: &Config, frame: u64, p: &mut PixmapMut, first: bool) {
        #[cfg(feature = "row-cache")]
        if c.scene == "list" && c.w == 800 && c.h == 600 && c.count >= 100 {
            self.cached_list(c, frame, p);
            return;
        }
        self.original(c, frame, p, first)
    }
    fn original(&mut self, c: &Config, frame: u64, p: &mut PixmapMut, first: bool) {
        if first || c.scene != "damage" {
            p.fill(bgra(BACK, 255));
        }
        ops(c, frame, |op| match op {
            Op::Rect(x, y, w, h, color, a) => {
                let mut paint = Paint::default();
                paint.set_color(bgra(color, a));
                if let Some(rect) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
                    p.fill_rect(rect, &paint, Transform::identity(), None);
                }
            }
            Op::Label(x, y, s, text) => self.label(p, x, y, s, &text),
            Op::Image(x, y, s) => {
                let photo = self.photo.get_or_insert_with(|| {
                    let mut data = pixels();
                    for px in data.chunks_exact_mut(4) {
                        px.swap(0, 2)
                    }
                    Pixmap::from_vec(data, IntSize::from_wh(128, 128).unwrap()).unwrap()
                });
                let ratio = s as f32 / 128.;
                let paint = PixmapPaint {
                    quality: FilterQuality::Bilinear,
                    ..Default::default()
                };
                p.draw_pixmap(
                    0,
                    0,
                    photo.as_ref(),
                    &paint,
                    Transform::from_row(ratio, 0., 0., ratio, x as f32, y as f32),
                    None,
                );
            }
        });
    }
}
struct Slot {
    buffer: wl_buffer::WlBuffer,
    map: memmap2::MmapMut,
    busy: bool,
    fresh: bool,
}
struct Window {
    surface: wl_surface::WlSurface,
    _role: xdg_toplevel::XdgToplevel,
    slots: Vec<Slot>,
    pending: bool,
    last: Option<u64>,
}
struct App {
    c: Config,
    windows: Vec<Window>,
    assets: Assets,
    shm: wl_shm::WlShm,
}
impl App {
    fn draw(&mut self, i: usize, q: &QueueHandle<Self>) {
        let win = &mut self.windows[i];
        let c = &self.c;
        if !win.pending {
            return;
        }
        if let Some(last) = win.last {
            if c.rate == 0 {
                return;
            }
            std::thread::sleep(c.delay(last));
        }
        let tick = c.tick();
        let (w, h) = (c.w, c.h);
        let index = win
            .slots
            .iter()
            .position(|slot| !slot.busy)
            .unwrap_or(win.slots.len());
        if index == win.slots.len() {
            if index >= 3 {
                return;
            }
            let len = (w * h * 4) as i32;
            let path = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap())
                .join(format!("tiny-{}-{i}-{index}", std::process::id()));
            let f = OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .open(&path)
                .unwrap();
            std::fs::remove_file(path).unwrap();
            f.set_len(len as u64).unwrap();
            let pool = self.shm.create_pool(f.as_fd(), len, q, ());
            let buffer = pool.create_buffer(
                0,
                w as i32,
                h as i32,
                w as i32 * 4,
                wl_shm::Format::Argb8888,
                q,
                (i, index),
            );
            pool.destroy();
            // Anonymous, unlinked file. A slot is never changed before wl_buffer.release.
            let map = unsafe { memmap2::MmapMut::map_mut(&f).unwrap() };
            win.slots.push(Slot {
                buffer,
                map,
                busy: false,
                fresh: true,
            });
        }
        let slot = &mut win.slots[index];
        self.assets.paint(
            c,
            tick,
            &mut PixmapMut::from_bytes(&mut slot.map, w, h).unwrap(),
            slot.fresh,
        );
        slot.busy = true;
        slot.fresh = false;
        win.surface.attach(Some(&slot.buffer), 0, 0);
        let width = if win.last.is_some() && c.scene == "damage" {
            w * c.count / 100
        } else {
            w
        };
        win.surface.damage_buffer(0, 0, width as i32, h as i32);
        if c.rate > 0 {
            win.surface.frame(q, i);
        }
        win.surface.commit();
        win.last = Some(tick);
        win.pending = false;
        eprintln!(
            "draw {} {} {}x{}",
            tick,
            c.origin.elapsed().as_micros(),
            w,
            h
        );
    }
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<xdg_wm_base::XdgWmBase, ()> for App {
    fn event(
        _: &mut Self,
        wm: &xdg_wm_base::XdgWmBase,
        ev: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = ev {
            wm.pong(serial)
        }
    }
}
impl Dispatch<xdg_surface::XdgSurface, usize> for App {
    fn event(
        app: &mut Self,
        s: &xdg_surface::XdgSurface,
        ev: xdg_surface::Event,
        i: &usize,
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = ev {
            s.ack_configure(serial);
            if app.windows[*i].last.is_none() {
                app.windows[*i].pending = true;
                app.draw(*i, q);
            }
        }
    }
}
impl Dispatch<wl_buffer::WlBuffer, (usize, usize)> for App {
    fn event(
        app: &mut Self,
        _: &wl_buffer::WlBuffer,
        ev: wl_buffer::Event,
        &(i, j): &(usize, usize),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = ev {
            app.windows[i].slots[j].busy = false;
            app.draw(i, q)
        }
    }
}
impl Dispatch<wl_callback::WlCallback, usize> for App {
    fn event(
        app: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        i: &usize,
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        app.windows[*i].pending = true;
        app.draw(*i, q);
    }
}
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore xdg_toplevel::XdgToplevel);
fn main() {
    let c = Config::read();
    let conn = Connection::connect_to_env().unwrap();
    let (globals, mut queue) = registry_queue_init::<App>(&conn).unwrap();
    let q = queue.handle();
    let comp: wl_compositor::WlCompositor = globals.bind(&q, 4..=4, ()).unwrap();
    let wm: xdg_wm_base::XdgWmBase = globals.bind(&q, 1..=1, ()).unwrap();
    let shm = globals.bind(&q, 1..=1, ()).unwrap();
    let mut windows = vec![];
    for i in 0..c.windows as usize {
        let surface = comp.create_surface(&q, ());
        let xdg = wm.get_xdg_surface(&surface, &q, i);
        let role = xdg.get_toplevel(&q, ());
        role.set_title("Graphics lab".into());
        role.set_app_id("lab.tiny".into());
        if c.w == 1920 && c.h == 1080 {
            role.set_fullscreen(None)
        }
        surface.commit();
        windows.push(Window {
            surface,
            _role: role,
            slots: vec![],
            pending: false,
            last: None,
        });
    }
    let mut state = App {
        c,
        windows,
        shm,
        assets: Assets::default(),
    };
    loop {
        queue.blocking_dispatch(&mut state).unwrap();
    }
}

#[cfg(all(test, feature = "row-cache"))]
#[test]
fn list_pixels_survive_clipping_and_reuse() {
    let mut assets = Assets::default();
    let mut original = Pixmap::new(800, 600).unwrap();
    let mut cached = original.clone();
    for count in [100, 1000, 10000] {
        let c = Config {
            scene: "list".to_owned(),
            w: 800,
            h: 600,
            rate: 60,
            count,
            origin: std::time::Instant::now(),
            windows: 1,
        };
        for frame in [0, 1, 2, 3, 4, 5, 6, 7, 20, 549, 550, 9999] {
            assets.original(&c, frame, &mut original.as_mut(), true);
            assets.paint(&c, frame, &mut cached.as_mut(), false);
            assert!(
                original.data() == cached.data(),
                "pixel mismatch at {count}, frame {frame}"
            );
            assert!(assets.rows.len() <= 23);
        }
    }
}
