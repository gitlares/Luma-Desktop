//! Pointer images and the waiting ball. Apps load the same Xcursor theme for cursors
//! they draw themselves. Nothing here wakes an idle session: clients are only asked for
//! a reply after input reaches them, and frames advance only while an animation shows.
#![cfg_attr(feature = "vulkan-lab", allow(dead_code))]
use super::*;
use smithay::{
    backend::renderer::element::memory::MemoryRenderBuffer,
    input::pointer::{CursorIcon, CursorImageStatus},
    wayland::shell::xdg::ShellClient,
};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
};

/// Logical size of the artwork and the nominal Xcursor size it is filed under.
const CANVAS: i32 = 32;
const NOMINAL: f64 = 24.;
/// Unanswered input for this long shows the ball over that app's windows.
const PATIENCE: Duration = Duration::from_secs(2);
const ASK_AGAIN: Duration = Duration::from_secs(1);

struct Image {
    frames: Vec<MemoryRenderBuffer>,
    size: (i32, i32),
    logical: (i32, i32),
    hot: (i32, i32),
    delay: Duration,
}
#[derive(Debug, PartialEq)]
struct Raw {
    size: (i32, i32),
    hot: (i32, i32),
    delay: u32,
    pixels: Vec<u8>,
}

fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
fn words<const N: usize>(f: &mut impl Read) -> io::Result<[u32; N]> {
    let mut out = [0; N];
    for v in &mut out {
        let mut b = [0; 4];
        f.read_exact(&mut b)?;
        *v = u32::from_le_bytes(b);
    }
    Ok(out)
}
/// Reads only the images closest to the nominal size.
fn parse(f: &mut (impl Read + Seek), nominal: u32) -> io::Result<Vec<Raw>> {
    const IMAGE: u32 = 0xfffd0002;
    let [magic, header, _, count] = words(f)?;
    if magic != u32::from_le_bytes(*b"Xcur") || count > 4096 {
        return Err(bad());
    }
    f.seek(SeekFrom::Start(header.into()))?;
    let mut entries = vec![];
    for _ in 0..count {
        let [kind, size, offset] = words(f)?;
        if kind == IMAGE {
            entries.push((size, offset));
        }
    }
    let best = entries
        .iter()
        .map(|e| e.0)
        .min_by_key(|s| s.abs_diff(nominal))
        .ok_or_else(bad)?;
    entries
        .into_iter()
        .filter(|e| e.0 == best)
        .map(|(_, offset)| {
            f.seek(SeekFrom::Start(offset.into()))?;
            let [_, kind, _, _, w, h, x, y, delay] = words(f)?;
            if kind != IMAGE || !(1..=256).contains(&w) || !(1..=256).contains(&h) || x > w || y > h
            {
                return Err(bad());
            }
            let mut pixels = vec![0; (w * h * 4) as usize];
            f.read_exact(&mut pixels)?;
            Ok(Raw {
                size: (w as i32, h as i32),
                hot: (x as i32, y as i32),
                delay,
                pixels,
            })
        })
        .collect()
}
fn load(folder: &std::path::Path, icon: CursorIcon, nominal: u32) -> io::Result<Image> {
    let raw = parse(&mut File::open(folder.join(icon.name()))?, nominal)?;
    let first = raw.first().ok_or_else(bad)?;
    Ok(Image {
        size: first.size,
        logical: (CANVAS, CANVAS),
        hot: first.hot,
        delay: Duration::from_millis(first.delay.max(16).into()),
        frames: raw
            .iter()
            .map(|r| {
                MemoryRenderBuffer::from_slice(
                    &r.pixels,
                    Fourcc::Argb8888,
                    r.size,
                    1,
                    Transform::Normal,
                    None,
                )
            })
            .collect(),
    })
}
/// The theme is a build product. Never leave the session without a pointer if it is missing.
fn plain() -> Option<Image> {
    #[cfg(feature = "monitor")]
    return Some(Image {
        frames: vec![MemoryRenderBuffer::from_slice(
            &monitor::cursor_pixels(),
            Fourcc::Abgr8888,
            (24, 28),
            1,
            Transform::Normal,
            None,
        )],
        size: (24, 28),
        logical: (24, 28),
        hot: (0, 0),
        delay: Duration::ZERO,
    });
    #[cfg(not(feature = "monitor"))]
    None
}

struct Ping {
    id: ClientId,
    shell: ShellClient,
    since: Instant,
    late: bool,
}

pub(super) struct Cursor {
    folder: PathBuf,
    /// Viewers draw their own pointer, so a virtual output only shows ours on request.
    drawn: bool,
    nominal: u32,
    status: CursorImageStatus,
    images: HashMap<CursorIcon, Option<Image>>,
    shown: Option<CursorIcon>,
    started: Instant,
    next: Option<Instant>,
    pings: Vec<Ping>,
    asked: Option<(ClientId, Instant)>,
}
impl Cursor {
    pub(super) fn new(direct: bool, scale: f64) -> Self {
        Self {
            folder: std::env::var_os("LUMA_CURSORS")
                .map(PathBuf::from)
                .unwrap_or_default(),
            drawn: direct || std::env::var("LUMA_CURSOR").as_deref() == Ok("1"),
            nominal: (NOMINAL * scale).round() as u32,
            status: CursorImageStatus::default_named(),
            images: HashMap::new(),
            shown: None,
            started: Instant::now(),
            next: None,
            pings: vec![],
            asked: None,
        }
    }
    fn ask(&mut self, w: &Window) {
        let now = Instant::now();
        let Some(id) = top(w).wl_surface().client().map(|c| c.id()) else {
            return;
        };
        let recent =
            |(last, at): &(ClientId, Instant)| *last == id && now.duration_since(*at) < ASK_AGAIN;
        if !self.drawn
            || self.asked.as_ref().is_some_and(recent)
            || self.pings.iter().any(|p| p.id == id)
        {
            return;
        }
        let shell = top(w).client();
        if shell.send_ping(SERIAL_COUNTER.next_serial()).is_ok() {
            self.asked = Some((id.clone(), now));
            self.pings.push(Ping {
                id,
                shell,
                since: now,
                late: false,
            });
        }
    }
    /// When to look again, if anything is pending. Silent apps are noticed only once.
    pub(super) fn wake(&self) -> Option<Instant> {
        self.pings
            .iter()
            .filter(|p| !p.late)
            .map(|p| p.since + PATIENCE)
            .chain(self.next)
            .min()
    }
    /// Returns whether the pointer must be drawn again.
    pub(super) fn due(&mut self, now: Instant) -> bool {
        let mut due = self.next.is_some_and(|t| t <= now);
        if due {
            self.next = None;
        }
        self.pings.retain(|p| p.shell.alive());
        for p in &mut self.pings {
            if !p.late && p.since + PATIENCE <= now {
                p.late = true;
                due = true;
            }
        }
        due
    }
    /// Keep still images. Animations are larger and rare, so drop them once hidden.
    fn show(&mut self, icon: Option<CursorIcon>, now: Instant) {
        if self.shown != icon {
            self.shown = icon;
            self.started = now;
            self.images
                .retain(|_, i| i.as_ref().is_none_or(|i| i.frames.len() == 1));
        }
        self.next = None;
    }
}
fn step(elapsed: Duration, delay: Duration, frames: usize) -> (usize, Duration) {
    let n = (elapsed.as_nanos() / delay.as_nanos()) as u32;
    (n as usize % frames, delay * (n + 1))
}

impl App {
    /// Input was delivered to this window. Check that its app still answers.
    pub(super) fn expect_reply(&mut self, w: &Window) {
        self.cursor.ask(w);
    }
    pub(super) fn replied(&mut self, shell: &ShellClient) {
        let late = |p: &Ping| p.shell == *shell && p.late;
        self.dirty |= self.cursor.pings.iter().any(late);
        self.cursor.pings.retain(|p| p.shell != *shell);
    }
    pub(super) fn pointer_moved(&mut self) {
        self.dirty |= self.cursor.drawn;
    }
    pub(super) fn set_cursor(&mut self, status: CursorImageStatus) {
        if self.cursor.status != status {
            if let CursorImageStatus::Surface(s) = &status {
                self.output.enter(s);
            }
            self.cursor.status = status;
            self.dirty |= self.cursor.drawn;
        }
    }
    fn waiting(&self) -> bool {
        self.cursor.pings.iter().any(|p| p.late)
            && self
                .seat
                .get_pointer()
                .and_then(|p| p.current_focus())
                .and_then(|s| s.client())
                .is_some_and(|c| self.cursor.pings.iter().any(|p| p.late && p.id == c.id()))
    }
    /// The client surface used as a pointer, unless the ball replaces it.
    fn cursor_surface(&self) -> Option<&WlSurface> {
        match &self.cursor.status {
            CursorImageStatus::Surface(s) if s.is_alive() && !self.waiting() => Some(s),
            _ => None,
        }
    }
    pub(super) fn send_cursor_frame(&self, time: Duration) {
        if self.cursor.drawn
            && let Some(s) = self.cursor_surface()
        {
            smithay::desktop::utils::send_frames_surface_tree(
                s,
                &self.output,
                time,
                None,
                |_, _| Some(self.output.clone()),
            );
        }
    }
    #[cfg(not(feature = "vulkan-lab"))]
    pub(super) fn draw_cursor(&mut self, out: &mut Vec<Draw<'_>>) -> Result<()> {
        use smithay::{
            backend::renderer::element::surface::render_elements_from_surface_tree,
            input::pointer::CursorImageSurfaceData,
        };
        if !self.cursor.drawn {
            return Ok(());
        }
        let now = Instant::now();
        let at = self.pointer.to_physical(self.scale);
        if let Some(s) = self.cursor_surface().cloned() {
            self.cursor.show(None, now);
            let hot = with_states(&s, |d| {
                d.data_map
                    .get::<CursorImageSurfaceData>()
                    .map(|a| a.lock().unwrap().hotspot)
                    .unwrap_or_default()
            });
            let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                render_elements_from_surface_tree(
                    &mut self.renderer,
                    &s,
                    (at - hot.to_f64().to_physical(self.scale)).to_i32_round(),
                    self.scale,
                    1.,
                    Kind::Cursor,
                );
            out.extend(elements.into_iter().map(Draw::from));
            return Ok(());
        }
        let icon = match &self.cursor.status {
            _ if self.waiting() => CursorIcon::Wait,
            CursorImageStatus::Hidden => {
                self.cursor.show(None, now);
                return Ok(());
            }
            CursorImageStatus::Named(icon) => *icon,
            CursorImageStatus::Surface(_) => CursorIcon::Default,
        };
        let c = &mut self.cursor;
        c.show(Some(icon), now);
        for i in [icon, CursorIcon::Default] {
            if !c.images.contains_key(&i) {
                let image = load(&c.folder, i, c.nominal).ok();
                let image = image.or_else(|| (i == CursorIcon::Default).then(plain).flatten());
                c.images.insert(i, image);
            }
            let Some(Some(image)) = c.images.get(&i) else {
                continue;
            };
            let mut frame = 0;
            if image.frames.len() > 1 {
                let (n, next) = step(now - c.started, image.delay, image.frames.len());
                frame = n;
                c.next = Some(c.started + next);
            }
            // Theme images match the output scale exactly, so texels map to pixels.
            let (w, h) = image.size;
            let hot = Point::<i32, smithay::utils::Physical>::from(image.hot);
            out.push(
                MemoryRenderBufferRenderElement::from_buffer(
                    &mut self.renderer,
                    at.to_i32_round::<i32>().to_f64() - hot.to_f64(),
                    &image.frames[frame],
                    None,
                    Some(Rectangle::from_size((w as f64, h as f64).into())),
                    Some(image.logical.into()),
                    Kind::Cursor,
                )?
                .into(),
            );
            break;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn theme(images: &[(u32, u32, u32)]) -> io::Cursor<Vec<u8>> {
        let mut out = b"Xcur".to_vec();
        let mut put = |v: &[u32]| out.extend(v.iter().flat_map(|n| n.to_le_bytes()));
        put(&[16, 0x10000, images.len() as u32]);
        let mut offset = 16 + 12 * images.len() as u32;
        for &(nominal, width, _) in images {
            put(&[0xfffd0002, nominal, offset]);
            offset += 36 + width * width * 4;
        }
        for &(nominal, width, delay) in images {
            put(&[36, 0xfffd0002, nominal, 1, width, width, 1, 2, delay]);
            put(&vec![nominal; (width * width) as usize]);
        }
        io::Cursor::new(out)
    }
    #[test]
    fn reads_every_frame_of_the_closest_size() {
        let mut f = theme(&[(24, 4, 33), (24, 4, 33), (48, 8, 33)]);
        let small = parse(&mut f, 24).unwrap();
        assert_eq!(small.len(), 2);
        assert_eq!(
            (small[0].size, small[0].hot, small[0].delay),
            ((4, 4), (1, 2), 33)
        );
        f.set_position(0);
        let large = parse(&mut f, 42).unwrap();
        assert_eq!((large.len(), large[0].pixels.len()), (1, 256));
    }
    #[test]
    fn rejects_damaged_themes() {
        assert!(parse(&mut io::Cursor::new(b"nope".to_vec()), 24).is_err());
        assert!(parse(&mut theme(&[]), 24).is_err());
        let mut short = theme(&[(24, 4, 0)]).into_inner();
        short.truncate(60);
        assert!(parse(&mut io::Cursor::new(short), 24).is_err());
        assert!(parse(&mut theme(&[(24, 300, 0)]), 24).is_err());
    }
    #[test]
    fn animation_follows_the_clock() {
        let d = Duration::from_millis(33);
        assert_eq!(step(Duration::ZERO, d, 30), (0, d));
        assert_eq!(step(d * 31, d, 30), (1, d * 32));
    }
}
