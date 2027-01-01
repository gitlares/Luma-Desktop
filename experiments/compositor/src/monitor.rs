//! Single-screen Magnolia laboratory. libseat manages access to DRM and input devices.
//! Losing the seat pauses output and input until it returns. Never open evdev devices out of session.
use super::*;
use ::input::event::keyboard::KeyboardEventTrait;
use ::input::{
    Event, Libinput, LibinputInterface,
    event::{
        keyboard::{KeyState, KeyboardEvent},
        pointer::{Axis, ButtonState, PointerEvent, PointerScrollEvent},
    },
};
use smithay::{
    backend::allocator::{
        dmabuf::AsDmabuf,
        gbm::{GbmBuffer, GbmDevice},
    },
    reexports::drm::{
        self,
        control::{self as kms, Device},
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    os::fd::BorrowedFd,
    path::Path,
    rc::Rc,
};

#[cfg(not(feature = "vulkan-lab"))]
use smithay::backend::renderer::element::memory::MemoryRenderBuffer;
type SeatHandle = Rc<RefCell<libseat::Seat>>;
struct Access {
    seat: SeatHandle,
    devices: HashMap<i32, libseat::Device>,
}
impl LibinputInterface for Access {
    fn open_restricted(&mut self, path: &Path, _flags: i32) -> std::result::Result<OwnedFd, i32> {
        let mut seat = self.seat.borrow_mut();
        let device = seat.open_device(&path).map_err(|e| e.0)?;
        let fd = match device.as_fd().try_clone_to_owned() {
            Ok(fd) => fd,
            Err(e) => {
                let _ = seat.close_device(device);
                return Err(e.raw_os_error().unwrap_or(libc::EIO));
            }
        };
        self.devices.insert(fd.as_raw_fd(), device);
        Ok(fd)
    }
    fn close_restricted(&mut self, fd: OwnedFd) {
        if let Some(dev) = self.devices.remove(&fd.as_raw_fd()) {
            let _ = self.seat.borrow_mut().close_device(dev);
        }
    }
}
/// Seat notifications arrive inside libseat's dispatch. Record them and act afterwards.
/// A loss stays recorded even if the seat returns within the same dispatch.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Link {
    enabled: bool,
    lost: bool,
}
impl Link {
    fn enable(self) -> Self {
        Self {
            enabled: true,
            ..self
        }
    }
    fn disable(self) -> Self {
        Self {
            enabled: false,
            lost: true,
        }
    }
}
struct Card(OwnedFd);
impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl drm::Device for Card {}
impl Device for Card {}
impl Card {
    /// The descriptor may block, so never read without a pending event.
    fn readable(&self) -> bool {
        let mut fd = libc::pollfd {
            fd: self.0.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        unsafe { libc::poll(&mut fd, 1, 0) == 1 && fd.revents & libc::POLLIN != 0 }
    }
}

struct Scanout {
    fb: kms::framebuffer::Handle,
    dma: Dmabuf,
    _bo: GbmBuffer,
}

pub struct Monitor {
    seat: SeatHandle,
    link: Rc<Cell<Link>>,
    paused: bool,
    input: Libinput,
    card: Card,
    connector: kms::connector::Handle,
    crtc: kms::crtc::Handle,
    timing: kms::Mode,
    /// The display chosen at startup. It comes back into use when it is plugged in again.
    home: kms::connector::Handle,
    /// Displays that refused a picture since the last change.
    refused: Vec<kms::connector::Handle>,
    hotplug: super::hotplug::Hotplug,
    dark: bool,
    recheck: bool,
    pub mode: kms::Mode,
    pub mm: (i32, i32),
    buffers: [Scanout; 2],
    frames: usize,
    trace: bool,
    submitted: Instant,
    pending: bool,
    point: (f64, f64),
    remote: Option<super::remote::Controller>,
    #[cfg(not(feature = "vulkan-lab"))]
    pub cursor: MemoryRenderBuffer,
}

pub(super) fn cursor_pixels() -> Vec<u8> {
    let mut rgba = vec![0u8; 24 * 28 * 4];
    let inside = |x: i32, y: i32| {
        (y >= 1 && y <= 21 && x >= 1 && x * 5 <= 4 * y + 2 && (x <= 7 || y <= 15))
            || (y >= 13 && y <= 24 && (10..=18).contains(&(2 * x - y + 10)))
    };
    for y in 0..28 {
        for x in 0..24 {
            let i = ((y * 24 + x) * 4) as usize;
            if inside(x, y) {
                rgba[i..i + 4].copy_from_slice(&[16, 17, 22, 255]);
            } else if (-1..=1).any(|a| (-1..=1).any(|b| inside(x + a, y + b))) {
                rgba[i..i + 4].fill(255);
            }
        }
    }
    rgba
}
#[cfg(not(feature = "vulkan-lab"))]
fn arrow() -> MemoryRenderBuffer {
    MemoryRenderBuffer::from_slice(
        &cursor_pixels(),
        Fourcc::Abgr8888,
        (24, 28),
        1,
        Transform::Normal,
        None,
    )
}

fn active_seat() -> Result<(libseat::Seat, Rc<Cell<Link>>)> {
    if unsafe { libc::geteuid() } == 0 || std::env::var_os("LUMA_PREVIEW").is_some() {
        return Err("Monitor requires an unprivileged user and no remote viewer".into());
    }
    let link = Rc::new(Cell::new(Link::default()));
    let events = link.clone();
    let mut seat = libseat::Seat::open(move |_, e| {
        events.set(match e {
            libseat::SeatEvent::Enable => events.get().enable(),
            libseat::SeatEvent::Disable => events.get().disable(),
        })
    })?;
    // After a failure the user may be on another console. Wait for their return.
    let recovery = std::env::var_os("LUMA_RECOVERY").is_some();
    let mut tries = 0;
    while !link.get().enabled && (recovery || tries < 40) {
        tries += 1;
        seat.dispatch(250)?;
        if link.get().lost {
            // Nothing is open yet, so acknowledge at once.
            link.set(Link {
                lost: false,
                ..link.get()
            });
            seat.disable()?;
        }
    }
    if !link.get().enabled {
        return Err("Inactive seat".into());
    }

    Ok((seat, link))
}

fn built_in(con: &kms::connector::Info) -> bool {
    use kms::connector::Interface;
    matches!(
        con.interface(),
        Interface::EmbeddedDisplayPort | Interface::LVDS | Interface::DSI
    )
}

fn select(card: &Card, res: &kms::ResourceHandles) -> Result<(kms::connector::Info, kms::Mode)> {
    use kms::connector::State;
    let requested = std::env::var("LUMA_MODE")
        .ok()
        .filter(|s| s != "auto")
        .map(|s| display::dimensions(&s))
        .transpose()?;
    let hz = std::env::var("LUMA_REFRESH")
        .ok()
        .filter(|s| s != "auto")
        .map(|s| s.parse::<u32>())
        .transpose()?;
    let mut outputs = res
        .connectors()
        .iter()
        .filter_map(|&c| card.get_connector(c, true).ok())
        .filter(|c| c.state() == State::Connected)
        .filter_map(|con| {
            let index = display::choose(
                con.modes().iter().map(|m| display::Candidate {
                    size: (m.size().0.into(), m.size().1.into()),
                    mhz: if m.hsync().2 == 0 || m.vsync().2 == 0 {
                        0
                    } else {
                        Mode::from(*m).refresh
                    },
                    preferred: m.mode_type().contains(kms::ModeTypeFlags::PREFERRED),
                    progressive: !m.flags().contains(kms::ModeFlags::INTERLACE),
                }),
                requested,
                hz,
            )?;
            let mode = con.modes()[index];
            Some((con, mode))
        })
        .collect::<Vec<_>>();
    if outputs.len() > 1 {
        eprintln!("Multiple outputs detected. Using one display in the single-output lab.");
    }
    // Someone who plugs in a monitor wants to see the desktop there.
    outputs.sort_by_key(|(c, _)| built_in(c));
    outputs
        .into_iter()
        .next()
        .ok_or_else(|| "No connected output supports the requested mode".into())
}

fn crtc_for(
    card: &Card,
    res: &kms::ResourceHandles,
    con: &kms::connector::Info,
) -> Option<kms::crtc::Handle> {
    con.encoders()
        .iter()
        .filter_map(|&e| card.get_encoder(e).ok())
        .find_map(|e| {
            e.crtc()
                .or_else(|| res.filter_crtcs(e.possible_crtcs()).first().copied())
        })
}

/// Show a picture of the same size on another display. Laptop panels list only their
/// own size, and the driver scales smaller ones if the refresh rate matches.
fn timing_for(wanted: kms::Mode, modes: &[kms::Mode]) -> kms::Mode {
    if modes.contains(&wanted) {
        return wanted;
    }
    if let Some(same) = modes.iter().find(|m| m.size() == wanted.size()) {
        return *same;
    }
    match modes.first() {
        Some(own) if own.vrefresh() != wanted.vrefresh() && wanted.vrefresh() != 0 => {
            at_refresh(wanted, own.vrefresh())
        }
        _ => wanted,
    }
}
fn at_refresh(mut mode: kms::Mode, hz: u32) -> kms::Mode {
    let clock = mode.clock() as u64 * hz as u64 / mode.vrefresh() as u64;
    // drm-rs cannot edit a mode. It is a transparent drm_mode_modeinfo, whose kernel
    // layout starts with the clock, followed by ten u16 and the refresh rate.
    unsafe {
        let raw = (&raw mut mode).cast::<u32>();
        raw.write(clock as u32);
        raw.add(6).write(hz);
    }
    mode
}

// Probe with the session's own permissions before the launcher sizes the wallpaper.
pub fn probe() -> Result<()> {
    let (mut seat, _link) = active_seat()?;
    let requested = std::env::var_os("LUMA_RENDER_NODE").map(PathBuf::from);
    let mut options = vec![];
    for dev in smithay::backend::egl::EGLDevice::enumerate()? {
        let (Ok(render), Ok(node)) = (dev.render_device_path(), dev.drm_device_path()) else {
            continue;
        };
        if requested.as_ref().is_some_and(|p| *p != render) {
            continue;
        }
        let Ok(gpu) = seat.open_device(&node) else {
            continue;
        };
        let card = Card(gpu.as_fd().try_clone_to_owned()?);
        if let Ok(res) = card.resource_handles()
            && let Ok((con, mode)) = select(&card, &res)
        {
            options.push((built_in(&con), render, mode.size()));
        }
        drop(card);
        seat.close_device(gpu)?;
    }
    options.sort();
    let (_, render, (w, h)) = options
        .first()
        .ok_or("No accessible display with matching mode and render node")?;
    display::dimensions(&format!("{w}x{h}"))?;
    println!("{} {w}x{h}", render.display());
    Ok(())
}
impl Monitor {
    pub fn open(node: &Path) -> Result<Self> {
        let (mut seat, link) = active_seat()?;
        let gpu = seat.open_device(&node)?;
        let card = Card(gpu.as_fd().try_clone_to_owned()?);
        let gbm = GbmDevice::new(gpu.as_fd().try_clone_to_owned()?)?;
        let res = card.resource_handles()?;
        let (con, mode) = select(&card, &res)?;
        let size = mode.size();
        let mm = con
            .size()
            .map(|(w, h)| (w as i32, h as i32))
            .unwrap_or_default();
        let crtc = crtc_for(&card, &res, &con).ok_or("No CRTC")?;
        let make = || -> Result<Scanout> {
            #[cfg(feature = "vulkan-lab")]
            let bo = GbmBuffer::from_bo(
                gbm.create_buffer_object_with_modifiers::<()>(
                    size.0 as u32,
                    size.1 as u32,
                    Fourcc::Xrgb8888,
                    std::iter::once(smithay::backend::allocator::Modifier::Linear),
                )?,
                false,
            );
            #[cfg(not(feature = "vulkan-lab"))]
            let bo = GbmBuffer::from_bo(
                gbm.create_buffer_object::<()>(
                    size.0 as u32,
                    size.1 as u32,
                    Fourcc::Xrgb8888,
                    smithay::backend::allocator::gbm::GbmBufferFlags::SCANOUT
                        | smithay::backend::allocator::gbm::GbmBufferFlags::RENDERING
                        | smithay::backend::allocator::gbm::GbmBufferFlags::LINEAR,
                )?,
                false,
            );
            let fb = card.add_framebuffer(&bo, 24, 32)?;
            Ok(Scanout {
                fb,
                dma: bo.export()?,
                _bo: bo,
            })
        };
        let buffers = [make()?, make()?];
        let seat = Rc::new(RefCell::new(seat));
        let mut input = Libinput::new_with_udev(Access {
            seat: seat.clone(),
            devices: HashMap::new(),
        });
        input
            .udev_assign_seat("seat0")
            .map_err(|_| "libinput seat0")?;
        input.dispatch()?;
        let (mut keyboard, mut mouse) = (false, false);
        for e in &mut input {
            use ::input::{
                DeviceCapability,
                event::{DeviceEvent, EventTrait},
            };
            if let Event::Device(DeviceEvent::Added(dev)) = e {
                keyboard |= dev.device().has_capability(DeviceCapability::Keyboard);
                mouse |= dev.device().has_capability(DeviceCapability::Pointer);
            }
        }
        eprintln!(
            "KMS {:?} {:?} @ {} Hz keyboard={keyboard} pointer={mouse}",
            con.interface(),
            mode.size(),
            mode.vrefresh()
        );
        if !(keyboard && mouse) {
            return Err("Missing keyboard or pointer".into());
        }
        Ok(Self {
            seat,
            link,
            paused: false,
            input,
            card,
            connector: con.handle(),
            crtc,
            timing: mode,
            home: con.handle(),
            refused: vec![],
            hotplug: super::hotplug::Hotplug::new()?,
            dark: false,
            recheck: false,
            mode,
            mm,
            buffers,
            frames: 0,
            trace: std::env::var_os("LUMA_TIMING").is_some(),
            submitted: Instant::now(),
            pending: false,
            remote: if std::env::var("LUMA_LAB_INPUT").as_deref() == Ok("1") {
                let dir = std::path::PathBuf::from(
                    std::env::var_os("XDG_RUNTIME_DIR").ok_or("Missing runtime")?,
                );
                Some(super::remote::Controller::listen(&dir)?)
            } else {
                None
            },
            point: (size.0 as f64 / 2., size.1 as f64 / 2.),
            #[cfg(not(feature = "vulkan-lab"))]
            cursor: arrow(),
        })
    }
    pub fn fds(&mut self) -> Result<[i32; 5]> {
        let seat = self.seat.borrow_mut().get_fd()?.as_raw_fd();
        if self.paused {
            return Ok([seat, -1, -1, -1, -1]);
        }
        Ok([
            seat,
            self.input.as_fd().as_raw_fd(),
            self.card.as_fd().as_raw_fd(),
            self.remote.as_ref().map_or(-1, |r| r.fd()),
            self.hotplug.fd(),
        ])
    }
    /// Act on recorded seat changes. Returns whether devices may be used.
    fn follow_seat(&mut self, app: &mut App, time: u32) -> Result<bool> {
        // Opening and closing devices talks to the provider, so the state can change here.
        loop {
            let link = self.link.get();
            if link.lost {
                self.link.set(Link {
                    lost: false,
                    ..link
                });
                self.pause(app, time)?;
            } else if link.enabled && self.paused {
                self.resume(app)?;
            } else {
                return Ok(!self.paused);
            }
        }
    }
    fn pause(&mut self, app: &mut App, time: u32) -> Result<()> {
        if !self.paused {
            self.paused = true;
            // Closes every input device. Discard the releases it synthesizes.
            self.input.suspend();
            self.input.by_ref().for_each(drop);
            if let Some(r) = self.remote.as_mut() {
                r.suspend();
            }
            app.suspend_input(time);
            eprintln!("Seat paused");
        }
        // Only acknowledge once nothing uses the devices.
        self.seat.borrow_mut().disable()?;
        Ok(())
    }
    fn resume(&mut self, app: &mut App) -> Result<()> {
        self.input.resume().map_err(|_| "libinput resume")?;
        self.input.dispatch()?;
        self.input.by_ref().for_each(drop);
        self.paused = false;
        // Another session owned the output. Start over with a mode set and a full redraw.
        self.restart();
        self.recheck = true;
        app.resume_input();
        app.dirty = true;
        eprintln!("Seat resumed");
        Ok(())
    }
    /// The driver may have dropped a flip or the picture while asleep. Input devices
    /// need nothing, because the kernel releases held keys before it sleeps.
    pub fn woke(&mut self) {
        self.restart();
        self.recheck = true;
    }
    /// Keep the current display while it works, go back to the first one when it returns
    /// and use any other meanwhile. Returns whether the picture must be drawn again.
    fn follow_outputs(&mut self) -> std::io::Result<bool> {
        let res = self.card.resource_handles()?;
        let mut outputs = res
            .connectors()
            .iter()
            .filter_map(|&c| self.card.get_connector(c, true).ok())
            .filter(|c| c.state() == kms::connector::State::Connected)
            .filter(|c| !self.refused.contains(&c.handle()))
            .collect::<Vec<_>>();
        outputs.sort_by_key(|c| {
            let c = (c.handle(), built_in(c));
            (c.0 != self.home, c.0 != self.connector, c.1)
        });
        let next = outputs
            .iter()
            .find_map(|c| Some((c, crtc_for(&self.card, &res, c)?)));
        let Some((con, crtc)) = next else {
            if !self.dark {
                eprintln!("No display connected");
                // Draw nothing meanwhile. The driver also finds a returning display more
                // reliably once the old picture is gone.
                let _ = self.card.set_crtc(self.crtc, None, (0, 0), &[], None);
                self.restart();
            }
            self.dark = true;
            return Ok(false);
        };
        if con.handle() == self.connector && !self.dark {
            return Ok(false);
        }
        eprintln!("Display changed to {con}");
        self.timing = timing_for(self.mode, con.modes());
        self.connector = con.handle();
        self.crtc = crtc;
        self.dark = false;
        self.restart();
        Ok(true)
    }
    fn restart(&mut self) {
        self.frames = 0;
        self.pending = false;
    }
    pub fn dispatch(&mut self, poll: &[libc::pollfd], app: &mut App, time: u32) -> Result<bool> {
        if poll[..3]
            .iter()
            .any(|p| p.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0)
        {
            return Err("Device disconnected".into());
        }
        if poll[0].revents != 0 {
            self.seat.borrow_mut().dispatch(0)?;
        }
        if !self.follow_seat(app, time)? {
            return Ok(true);
        }
        if poll[4].revents != 0 {
            self.recheck |= self.hotplug.take()?;
        }
        if std::mem::take(&mut self.recheck) {
            self.refused.clear();
            app.dirty |= self.follow_outputs()?;
        }
        if poll[3].revents != 0
            && let Some(r) = self.remote.as_mut()
        {
            r.dispatch(app, &mut self.point, self.mode.size(), time);
        }
        if poll[2].revents != 0 {
            for event in self.card.receive_events()? {
                if let kms::Event::PageFlip(flip) = event {
                    if self.trace {
                        eprintln!(
                            "flip {} {} {}",
                            flip.frame,
                            flip.duration.as_micros(),
                            self.submitted.elapsed().as_micros()
                        );
                    }
                    if self.frames == 2 {
                        eprintln!("KMS flip confirmed");
                    }
                    self.pending = false;
                }
            }
        }
        if poll[1].revents != 0 {
            self.input.dispatch()?;
            for event in &mut self.input {
                match event {
                    Event::Keyboard(KeyboardEvent::Key(k)) => {
                        let pressed = k.key_state() == KeyState::Pressed;
                        if let Some(vt) = app.key(k.key() + 8, pressed, time) {
                            if let Err(e) = self.seat.borrow_mut().switch_session(vt) {
                                eprintln!("Console {vt} unavailable: {e}");
                            }
                        } else if k.key() == 88 && pressed {
                            return Ok(false);
                        } // F12
                    }
                    Event::Pointer(p) => {
                        let mut mask = app.buttons;
                        let (w, h) = self.mode.size();
                        match p {
                            PointerEvent::Motion(m) => {
                                self.point.0 = (self.point.0 + m.dx()).clamp(0., (w - 1) as f64);
                                self.point.1 = (self.point.1 + m.dy()).clamp(0., (h - 1) as f64);
                            }
                            PointerEvent::Button(b) => {
                                let bit = match b.button() {
                                    272 => 1,
                                    273 => 4,
                                    274 => 2,
                                    _ => continue,
                                };
                                if b.button_state() == ButtonState::Pressed {
                                    mask |= bit
                                } else {
                                    mask &= !bit
                                }
                            }
                            PointerEvent::ScrollWheel(a) if a.has_axis(Axis::Vertical) => {
                                mask |= if a.scroll_value_v120(Axis::Vertical) < 0. {
                                    8
                                } else {
                                    16
                                };
                            }
                            _ => continue,
                        }
                        let (x, y) = (self.point.0 as u16, self.point.1 as u16);
                        app.mouse(x, y, mask, time);
                        if mask & 24 != 0 {
                            app.mouse(x, y, mask & 7, time)
                        }
                        app.dirty = true;
                    }
                    _ => {}
                }
            }
        }
        // Switching consoles may already have delivered the loss.
        self.follow_seat(app, time)?;
        Ok(true)
    }
    pub fn ready(&self) -> bool {
        !self.pending && !self.paused && !self.dark
    }
    /// The next presentation sets the mode. Earlier buffer contents no longer count.
    #[cfg(feature = "vulkan-lab")]
    pub fn starting(&self) -> bool {
        self.frames == 0
    }
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn age(&self) -> usize {
        if self.frames < 2 { 0 } else { 2 }
    }
    pub fn back(&mut self) -> &mut Dmabuf {
        &mut self.buffers[self.frames % 2].dma
    }
    /// Returns false if the output was not ours. The caller must draw again.
    pub fn present(&mut self) -> Result<bool> {
        match self.submit() {
            Ok(()) => Ok(true),
            // The kernel can revoke DRM master before the seat provider tells us.
            Err(e) if matches!(e.raw_os_error(), Some(libc::EACCES | libc::EBUSY)) => {
                if self.frames != 0 {
                    eprintln!("Output unavailable, retrying: {e}");
                }
                self.restart();
                Ok(false)
            }
            Err(e) => {
                eprintln!("The display refused the picture: {e}");
                self.refused.push(self.connector);
                if self.follow_outputs()? {
                    Ok(false)
                } else {
                    Err(e.into())
                }
            }
        }
    }
    /// Turn off the displays we do not draw on. They would keep the last console picture.
    fn blank_others(&self) -> std::io::Result<()> {
        for &crtc in self.card.resource_handles()?.crtcs() {
            if crtc != self.crtc && self.card.get_crtc(crtc)?.mode().is_some() {
                self.card.set_crtc(crtc, None, (0, 0), &[], None)?;
            }
        }
        Ok(())
    }
    fn submit(&mut self) -> std::io::Result<()> {
        let fb = self.buffers[self.frames % 2].fb;
        if self.frames == 0 {
            // We draw our own pointer. Drop any hardware cursor left by another session.
            #[allow(deprecated)]
            let _ = self
                .card
                .set_cursor(self.crtc, None::<&kms::dumbbuffer::DumbBuffer>);
            self.blank_others()?;
            self.card.set_crtc(
                self.crtc,
                Some(fb),
                (0, 0),
                &[self.connector],
                Some(self.timing),
            )?;
            // The mode set waited for earlier flips. Their events must not match a new one.
            while self.card.readable() {
                self.card.receive_events()?.for_each(drop);
            }
            eprintln!("KMS active");
        } else {
            self.card
                .page_flip(self.crtc, fb, kms::PageFlipFlags::EVENT, None)?;
            self.submitted = Instant::now();
            self.pending = true;
        }
        self.frames += 1;
        Ok(())
    }
}

#[test]
fn a_brief_seat_loss_is_never_missed() {
    let active = Link::default().enable();
    assert_eq!((active.enabled, active.lost), (true, false));
    let away = active.disable();
    assert_eq!((away.enabled, away.lost), (false, true));
    let bounced = away.enable();
    assert_eq!((bounced.enabled, bounced.lost), (true, true));
    assert_eq!(bounced.disable(), away);
}

#[test]
fn another_display_gets_the_same_size_at_its_own_refresh() {
    // struct drm_mode_modeinfo, 68 bytes: clock, ten u16, vrefresh, flags, type and name.
    let mode = |clock: u32, w: u16, h: u16, hz: u32| {
        let mut raw = [0u32; 17];
        raw[0] = clock;
        raw[1] = w as u32;
        raw[3] = (h as u32) << 16;
        raw[6] = hz;
        unsafe { std::mem::transmute::<[u32; 17], kms::Mode>(raw) }
    };
    let wanted = mode(174_500, 1920, 1080, 75);
    assert_eq!((wanted.size(), wanted.vrefresh()), ((1920, 1080), 75));
    let (panel, twin) = (mode(268_500, 2560, 1600, 60), mode(148_500, 1920, 1080, 60));
    assert_eq!(timing_for(wanted, &[twin, wanted]), wanted);
    assert_eq!(timing_for(wanted, &[panel, twin]), twin);
    let scaled = timing_for(wanted, &[panel]);
    assert_eq!(
        (scaled.size(), scaled.vrefresh(), scaled.clock()),
        ((1920, 1080), 60, 139_600)
    );
}
