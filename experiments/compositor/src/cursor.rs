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
/// Nominal sizes in the theme. The last two only serve enlarged pointers.
const SIZES: [u32; 7] = [24, 30, 36, 42, 48, 96, 192];
/// Unanswered input for this long shows the ball over that app's windows.
const PATIENCE: Duration = Duration::from_secs(2);
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// Holds one frame at a time. The rest of an animation stays in the file.
struct Image {
    source: Option<(File, Vec<u32>)>,
    frame: usize,
    buffer: MemoryRenderBuffer,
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
const IMAGE: u32 = 0xfffd0002;
/// Offsets of every frame in the smallest size that covers the request, or the largest one.
fn frames(f: &mut (impl Read + Seek), wanted: u32) -> io::Result<Vec<u32>> {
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
    let sizes = || entries.iter().map(|e| e.0);
    let best = sizes()
        .filter(|&s| s >= wanted)
        .min()
        .or_else(|| sizes().max())
        .ok_or_else(bad)?;
    entries.retain(|e| e.0 == best);
    Ok(entries.into_iter().map(|e| e.1).collect())
}
fn read(f: &mut (impl Read + Seek), offset: u32) -> io::Result<Raw> {
    f.seek(SeekFrom::Start(offset.into()))?;
    let [_, kind, _, _, w, h, x, y, delay] = words(f)?;
    let side = 1..=256;
    if kind != IMAGE || !side.contains(&w) || !side.contains(&h) || x > w || y > h {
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
}
impl Image {
    fn load(folder: &std::path::Path, icon: CursorIcon, wanted: u32) -> io::Result<Self> {
        let mut file = File::open(folder.join(icon.name()))?;
        let offsets = frames(&mut file, wanted)?;
        let raw = read(&mut file, offsets[0])?;
        Ok(Self {
            buffer: MemoryRenderBuffer::from_slice(
                &raw.pixels,
                Fourcc::Argb8888,
                raw.size,
                1,
                Transform::Normal,
                None,
            ),
            source: (offsets.len() > 1).then_some((file, offsets)),
            frame: 0,
            size: raw.size,
            logical: (CANVAS, CANVAS),
            hot: raw.hot,
            delay: Duration::from_millis(raw.delay.max(16).into()),
        })
    }
    /// Shows the frame for this moment. Returns when the next one is due.
    fn advance(&mut self, elapsed: Duration) -> Option<Duration> {
        let (file, offsets) = self.source.as_mut()?;
        let (frame, next) = step(elapsed, self.delay, offsets.len());
        if frame != self.frame
            && let Ok(raw) = read(file, offsets[frame])
            && raw.size == self.size
        {
            self.frame = frame;
            let _ = self.buffer.render().draw(|pixels| {
                pixels.copy_from_slice(&raw.pixels);
                Ok::<_, ()>(vec![Rectangle::from_size(raw.size.into())])
            });
        }
        Some(next)
    }
}
/// The theme is a build product. Never leave the session without a pointer if it is missing.
fn plain() -> Option<Image> {
    #[cfg(feature = "monitor")]
    return Some(Image {
        buffer: MemoryRenderBuffer::from_slice(
            &monitor::cursor_pixels(),
            Fourcc::Abgr8888,
            (24, 28),
            1,
            Transform::Normal,
            None,
        ),
        source: None,
        frame: 0,
        size: (24, 28),
        logical: (24, 28),
        hot: (0, 0),
        delay: Duration::ZERO,
    });
    #[cfg(not(feature = "monitor"))]
    None
}

/// Counts changes of direction along one axis.
#[derive(Default)]
struct Strokes {
    forward: bool,
    extreme: f64,
    turns: [Option<Instant>; 4],
}
impl Strokes {
    const LENGTH: f64 = 60.;
    const WINDOW: Duration = Duration::from_millis(600);
    /// True when this position completes a quick series of long opposite strokes.
    fn shaken(&mut self, at: f64, now: Instant) -> bool {
        let ahead = if self.forward {
            at - self.extreme
        } else {
            self.extreme - at
        };
        if ahead >= 0. {
            self.extreme = at;
        } else if -ahead >= Self::LENGTH {
            self.forward = !self.forward;
            self.extreme = at;
            self.turns.rotate_right(1);
            self.turns[0] = Some(now);
            return self.turns[3].is_some_and(|t| now.duration_since(t) <= Self::WINDOW);
        }
        false
    }
}
/// The chosen pointer size, plus the temporary enlargement while the pointer is shaken.
struct Zoom {
    size: f64,
    shake: bool,
    level: f64,
    until: Option<Instant>,
    ticked: Option<Instant>,
    axes: [Strokes; 2],
}
impl Zoom {
    const LARGEST: f64 = 4.;
    const HOLD: Duration = Duration::from_millis(400);
    fn new() -> Self {
        Self {
            size: 1.,
            shake: true,
            level: 1.,
            until: None,
            ticked: None,
            axes: Default::default(),
        }
    }
    fn moved(&mut self, at: Point<f64, Logical>, now: Instant) {
        let [x, y] = &mut self.axes;
        if (x.shaken(at.x, now) | y.shaken(at.y, now)) && self.shake {
            self.until = Some(now + Self::HOLD);
        }
    }
    /// Eases towards the wanted size. Returns when to look again, or None at rest.
    fn advance(&mut self, now: Instant) -> Option<Instant> {
        self.until = self.until.filter(|t| *t > now);
        let goal = if self.until.is_some() {
            Self::LARGEST
        } else {
            self.size
        };
        let pace = if goal > self.level { 0.06 } else { 0.09 };
        let dt = self
            .ticked
            .map_or(0.008, |t| (now - t).as_secs_f64().min(0.05));
        self.level += (goal - self.level) * (1. - (-dt / pace).exp());
        if (goal - self.level).abs() < 0.02 {
            self.level = goal;
            self.ticked = None;
            return self.until;
        }
        self.ticked = Some(now);
        Some(now)
    }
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
    scale: f64,
    zoom: Zoom,
    status: CursorImageStatus,
    images: HashMap<(CursorIcon, u32), Option<Image>>,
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
            scale,
            zoom: Zoom::new(),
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
    /// Theme size that covers the pointer at this enlargement.
    fn nominal(&self, level: f64) -> u32 {
        let wanted = (NOMINAL * self.scale * level - 0.01).ceil() as u32;
        SIZES.into_iter().find(|s| *s >= wanted).unwrap_or(SIZES[6])
    }
    /// Keep still images at the chosen size. Drop hidden animations and passing enlargements.
    fn show(&mut self, icon: Option<CursorIcon>, now: Instant) -> u32 {
        if self.shown != icon {
            self.shown = icon;
            self.started = now;
        }
        let (rest, current) = (self.nominal(self.zoom.size), self.nominal(self.zoom.level));
        self.images.retain(|(i, size), image| {
            let animated = image.as_ref().is_some_and(|i| i.source.is_some());
            (*size == rest || *size == current) && (!animated || Some(*i) == icon)
        });
        current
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
        // Scribbling or dragging back and forth is not a request to find the pointer.
        if self.cursor.drawn && self.buttons & 7 == 0 {
            self.cursor.zoom.moved(self.pointer, Instant::now());
        }
    }
    /// `cursor PERCENT SHAKE`, for example `cursor 150 1`. Preferences own the values.
    pub(super) fn cursor_command(&mut self, verb: &str) -> bool {
        let Some(values) = verb.strip_prefix("cursor ") else {
            return false;
        };
        if let Some((size, shake)) = values.split_once(' ')
            && let Ok(size @ 100..=400) = size.parse::<u32>()
            && matches!(shake, "0" | "1")
        {
            self.cursor.zoom.size = size as f64 / 100.;
            self.cursor.zoom.shake = shake == "1";
            self.dirty |= self.cursor.drawn;
        }
        true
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
        // Programs have no say over the lock screen.
        if self.lock.is_some() || self.resize_cursor().is_some() {
            return None;
        }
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
    pub(super) fn draw_cursor(
        &mut self,
        view: &heads::View,
        out: &mut Vec<Draw<'_>>,
    ) -> Result<()> {
        use smithay::{
            backend::renderer::element::surface::render_elements_from_surface_tree,
            input::pointer::CursorImageSurfaceData,
        };
        let inside = view.rect.to_f64().contains(self.pointer);
        let reach = view.rect.size.to_f64() + (600., 600.).into();
        let near = Rectangle::new(view.rect.loc.to_f64() - Point::from((300., 300.)), reach);
        if !self.cursor.drawn || !near.contains(self.pointer) {
            return Ok(());
        }
        // Images are chosen for the display the pointer is on.
        if inside && self.cursor.scale != view.scale {
            self.cursor.scale = view.scale;
            self.cursor.images.clear();
        }
        let now = Instant::now();
        let scale = view.scale;
        let at = (self.pointer - view.rect.loc.to_f64()).to_physical(scale);
        self.cursor.next = self.cursor.zoom.advance(now);
        let level = self.cursor.zoom.level;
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
                    (at - hot.to_f64().to_physical(scale)).to_i32_round(),
                    scale,
                    1.,
                    Kind::Cursor,
                );
            out.extend(elements.into_iter().map(|e| {
                if level == 1. {
                    e.into()
                } else {
                    RescaleRenderElement::from_element(e, at.to_i32_round(), level).into()
                }
            }));
            return Ok(());
        }
        let icon = if let Some(icon) = self.resize_cursor() {
            icon
        } else {
            match &self.cursor.status {
                _ if self.lock.is_some() => CursorIcon::Default,
                _ if self.waiting() => CursorIcon::Wait,
                CursorImageStatus::Hidden => {
                    self.cursor.show(None, now);
                    return Ok(());
                }
                CursorImageStatus::Named(icon) => *icon,
                CursorImageStatus::Surface(_) => CursorIcon::Default,
            }
        };
        let c = &mut self.cursor;
        let nominal = c.show(Some(icon), now);
        for i in [icon, CursorIcon::Default] {
            let image = c.images.entry((i, nominal)).or_insert_with(|| {
                let image = Image::load(&c.folder, i, nominal).ok();
                image.or_else(|| (i == CursorIcon::Default).then(plain).flatten())
            });
            let Some(image) = image else {
                continue;
            };
            if let Some(next) = image.advance(now - c.started) {
                let next = c.started + next;
                c.next = Some(c.next.map_or(next, |t| t.min(next)));
            }
            // At rest theme images match the output scale, so texels map to pixels.
            let (w, h) = (image.size.0 as f64, image.size.1 as f64);
            let side = |n: i32| (n as f64 * level).round() as i32;
            let logical = (side(image.logical.0), side(image.logical.1));
            let hot = Point::<f64, smithay::utils::Physical>::from((
                image.hot.0 as f64 * logical.0 as f64 * scale / w,
                image.hot.1 as f64 * logical.1 as f64 * scale / h,
            ));
            out.push(
                MemoryRenderBufferRenderElement::from_buffer(
                    &mut self.renderer,
                    (at - hot).to_i32_round::<i32>().to_f64(),
                    &image.buffer,
                    None,
                    Some(Rectangle::from_size((w, h).into())),
                    Some(logical.into()),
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
    fn reads_every_frame_of_the_size_that_covers_the_request() {
        let mut f = theme(&[(24, 4, 33), (24, 4, 33), (48, 8, 33)]);
        let small = frames(&mut f, 24).unwrap();
        assert_eq!(small.len(), 2);
        let first = read(&mut f, small[0]).unwrap();
        assert_eq!((first.size, first.hot, first.delay), ((4, 4), (1, 2), 33));
        for wanted in [25, 48, 192] {
            f.set_position(0);
            let large = frames(&mut f, wanted).unwrap();
            assert_eq!(large.len(), 1);
            assert_eq!(read(&mut f, large[0]).unwrap().pixels.len(), 256);
        }
    }
    #[test]
    fn rejects_damaged_themes() {
        assert!(frames(&mut io::Cursor::new(b"nope".to_vec()), 24).is_err());
        assert!(frames(&mut theme(&[]), 24).is_err());
        let mut short = theme(&[(24, 4, 0)]).into_inner();
        short.truncate(60);
        assert!(read(&mut io::Cursor::new(short), 28).is_err());
        assert!(read(&mut theme(&[(24, 300, 0)]), 28).is_err());
    }
    /// Back and forth over `width`, one stroke per `stroke` milliseconds.
    fn shake(width: f64, stroke: u64) -> bool {
        let (mut axis, start) = (Strokes::default(), Instant::now());
        (0..10).any(|i| {
            let at = if i % 2 == 0 { 0. } else { width };
            axis.shaken(500. + at, start + Duration::from_millis(stroke * i))
        })
    }
    #[test]
    fn only_quick_long_strokes_count_as_shaking() {
        assert!(shake(200., 90));
        assert!(!shake(200., 400));
        assert!(!shake(30., 90));
    }
    #[test]
    fn enlargement_grows_then_returns_to_rest() {
        let (mut zoom, start) = (Zoom::new(), Instant::now());
        assert_eq!(zoom.advance(start), None);
        zoom.until = Some(start + Zoom::HOLD);
        let at = |ms| start + Duration::from_millis(ms);
        for ms in (0..400).step_by(13) {
            assert!(zoom.advance(at(ms)).is_some());
        }
        assert_eq!(zoom.level, Zoom::LARGEST);
        for ms in (400..1400).step_by(13) {
            zoom.advance(at(ms));
        }
        assert_eq!((zoom.level, zoom.advance(at(1400))), (1., None));
    }
    #[test]
    fn animation_follows_the_clock() {
        let d = Duration::from_millis(33);
        assert_eq!(step(Duration::ZERO, d, 30), (0, d));
        assert_eq!(step(d * 31, d, 30), (1, d * 32));
    }
}
