//! Physical displays, which can come, go and change mode while the session runs. libseat manages access to DRM and input devices.
//! Losing the seat pauses output and input until it returns. Never open evdev devices out of session.
use super::*;
use ::input::event::keyboard::KeyboardEventTrait;
use ::input::{
    Event, Libinput, LibinputInterface,
    event::{
        DeviceEvent, EventTrait,
        gesture::{
            GestureEndEvent, GestureEvent, GestureEventCoordinates, GestureEventTrait,
            GestureHoldEvent, GesturePinchEvent, GesturePinchEventTrait, GestureSwipeEvent,
        },
        keyboard::{KeyState, KeyboardEvent},
        pointer::{Axis, ButtonState, PointerEvent, PointerScrollEvent},
    },
};
use smithay::{
    backend::input::AxisSource,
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

/// One display in use. The main one comes first.
struct Pipe {
    connector: kms::connector::Handle,
    key: String,
    crtc: kms::crtc::Handle,
    mode: kms::Mode,
    buffers: [Scanout; 2],
    /// Buffers of an earlier size. The display may still show one until the next mode set.
    retired: Vec<Scanout>,
    frames: usize,
    pending: bool,
    submitted: Instant,
}
impl Pipe {
    fn restart(&mut self) {
        self.frames = 0;
        self.pending = false;
    }
}

pub struct Monitor {
    seat: SeatHandle,
    link: Rc<Cell<Link>>,
    paused: bool,
    /// The displays have to be off, and whether they already are.
    resting: bool,
    off: bool,
    input: Libinput,
    /// Pointers, to configure again when a preference changes.
    devices: Vec<::input::Device>,
    card: Card,
    gbm: GbmDevice<OwnedFd>,
    /// Empty while no display is connected.
    pipes: Vec<Pipe>,
    layout: Vec<outputs::Part>,
    /// What the kernel reported at the last change, and the same for the display policy.
    found: Vec<kms::connector::Info>,
    connected: Vec<outputs::Connected>,
    news: bool,
    /// Displays that refused a picture since the last change.
    refused: Vec<kms::connector::Handle>,
    hotplug: super::hotplug::Hotplug,
    recheck: bool,
    trace: bool,
    remote: Option<super::remote::Controller>,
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

fn candidate(m: &kms::Mode) -> display::Candidate {
    display::Candidate {
        size: (m.size().0.into(), m.size().1.into()),
        mhz: if m.hsync().2 == 0 || m.vsync().2 == 0 {
            0
        } else {
            Mode::from(*m).refresh
        },
        preferred: m.mode_type().contains(kms::ModeTypeFlags::PREFERRED),
        progressive: !m.flags().contains(kms::ModeFlags::INTERLACE),
    }
}
fn millimeters(con: &kms::connector::Info) -> (i32, i32) {
    con.size()
        .map(|(w, h)| (w as i32, h as i32))
        .unwrap_or_default()
}
fn key(con: &kms::connector::Info) -> String {
    let (w, h) = millimeters(con);
    format!("{con}/{w}x{h}")
}
fn find(con: &kms::connector::Info, setting: &outputs::Setting) -> Option<kms::Mode> {
    let same = |m: &&kms::Mode| {
        let c = candidate(m);
        c.progressive && (c.size, c.mhz) == (setting.size, setting.mhz)
    };
    con.modes().iter().find(same).copied()
}
fn label(card: &Card, con: &kms::connector::Info) -> Option<String> {
    let properties = card.get_properties(con.handle()).ok()?;
    let edid = properties.iter().find_map(|(&id, &value)| {
        let info = card.get_property(id).ok()?;
        (info.name().to_bytes() == b"EDID").then_some(value)
    })?;
    outputs::product(&card.get_property_blob(edid).ok()?)
}
fn connected(card: &Card, res: &kms::ResourceHandles) -> Vec<kms::connector::Info> {
    res.connectors()
        .iter()
        .filter_map(|&c| card.get_connector(c, true).ok())
        .filter(|c| c.state() == kms::connector::State::Connected)
        .collect()
}
fn describe(card: &Card, found: &[kms::connector::Info]) -> Vec<outputs::Connected> {
    let all = found.iter().map(|con| outputs::Connected {
        name: con.to_string(),
        key: key(con),
        label: label(card, con).unwrap_or_default(),
        built_in: built_in(con),
        mm: millimeters(con),
        modes: outputs::usable(con.modes().iter().map(candidate)),
    });
    all.filter(|d| !d.modes.is_empty()).collect()
}
/// Launch options are for repeatable tests. They use one display and ignore what was saved.
fn requested(displays: &[outputs::Connected]) -> Result<Option<Vec<outputs::Part>>> {
    let option = |name| std::env::var(name).ok().filter(|s| s != "auto");
    let size = option("LUMA_MODE")
        .map(|s| display::dimensions(&s))
        .transpose()?;
    let hz = option("LUMA_REFRESH")
        .map(|s| s.parse::<u32>())
        .transpose()?;
    let fixed = cfg!(feature = "vulkan-lab") || option("LUMA_SCALE").is_some();
    if size.is_none() && hz.is_none() && !fixed {
        return Ok(None);
    }
    let pick = |d: &outputs::Connected| {
        let i = display::choose(d.modes.iter().copied(), size, hz)?;
        Some((
            d.built_in,
            outputs::Part {
                name: d.name.clone(),
                role: outputs::Role::Main,
                at: (0, 0),
                setting: outputs::Setting {
                    size: d.modes[i].size,
                    mhz: d.modes[i].mhz,
                    scale: None,
                },
            },
        ))
    };
    let best = displays.iter().filter_map(pick).min_by_key(|(panel, _)| *panel);
    let (_, part) = best.ok_or("No connected output supports the requested mode")?;
    Ok(Some(vec![part]))
}
fn select(displays: &[outputs::Connected]) -> Result<Vec<outputs::Part>> {
    let layout = match requested(displays)? {
        Some(layout) => layout,
        None => outputs::Saved::load().layout(displays),
    };
    if layout.is_empty() {
        return Err("No usable display connected".into());
    }
    Ok(layout)
}

/// Each display needs its own CRTC. Keep the one it already uses when possible.
fn crtc_for(
    card: &Card,
    res: &kms::ResourceHandles,
    con: &kms::connector::Info,
    taken: &[kms::crtc::Handle],
) -> Option<kms::crtc::Handle> {
    let encoders: Vec<_> = con
        .encoders()
        .iter()
        .filter_map(|&e| card.get_encoder(e).ok())
        .collect();
    let free = |c: &kms::crtc::Handle| !taken.contains(c);
    let current = encoders.iter().filter_map(|e| e.crtc()).find(free);
    current.or_else(|| {
        let possible = encoders
            .iter()
            .flat_map(|e| res.filter_crtcs(e.possible_crtcs()));
        possible.into_iter().find(free)
    })
}

fn allocate(card: &Card, gbm: &GbmDevice<OwnedFd>, size: (u16, u16)) -> Result<[Scanout; 2]> {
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
        let dma = bo.export()?;
        let fb = card.add_framebuffer(&bo, 24, 32)?;
        Ok(Scanout { fb, dma, _bo: bo })
    };
    let first = make()?;
    match make() {
        Ok(second) => Ok([first, second]),
        Err(e) => {
            let _ = card.destroy_framebuffer(first.fb);
            Err(e)
        }
    }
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
        {
            let displays = describe(&card, &connected(&card, &res));
            if let Ok(layout) = select(&displays) {
                let main = &layout[0];
                let panel = displays.iter().any(|d| d.name == main.name && d.built_in);
                options.push((panel, render, main.setting.size));
            }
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
        let found = connected(&card, &res);
        let connected = describe(&card, &found);
        let layout = select(&connected)?;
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
        let mut devices = vec![];
        for e in &mut input {
            use ::input::DeviceCapability;
            if let Event::Device(DeviceEvent::Added(added)) = &e {
                let dev = added.device();
                keyboard |= dev.has_capability(DeviceCapability::Keyboard);
                mouse |= dev.has_capability(DeviceCapability::Pointer);
            }
            if let Event::Device(e) = e {
                follow_device(&mut devices, e);
            }
        }
        eprintln!("Input keyboard={keyboard} pointer={mouse}");
        if !(keyboard && mouse) {
            return Err("Missing keyboard or pointer".into());
        }
        let mut monitor = Self {
            seat,
            link,
            paused: false,
            resting: false,
            off: false,
            input,
            devices,
            card,
            gbm,
            pipes: vec![],
            layout: vec![],
            found,
            connected,
            news: true,
            refused: vec![],
            hotplug: super::hotplug::Hotplug::new()?,
            recheck: false,
            trace: std::env::var_os("LUMA_TIMING").is_some(),
            remote: if std::env::var("LUMA_LAB_INPUT").as_deref() == Ok("1") {
                let dir = std::path::PathBuf::from(
                    std::env::var_os("XDG_RUNTIME_DIR").ok_or("Missing runtime")?,
                );
                Some(super::remote::Controller::listen(&dir)?)
            } else {
                None
            },
        };
        monitor.settle(layout)?;
        Ok(monitor)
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
            self.devices.clear();
            if let Some(r) = self.remote.as_mut() {
                r.suspend();
            }
            if app.lock.is_some() {
                app.lock = Some(Default::default());
                app.dirty = true;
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
        // Only the devices matter. Whatever was typed or moved while away is not ours.
        for e in &mut self.input {
            if let Event::Device(e) = e {
                follow_device(&mut self.devices, e);
            }
        }
        app.pointing.changed = true;
        self.paused = false;
        (self.resting, self.off) = (false, false);
        app.activity(0);
        // Someone else has used this computer meanwhile, or is about to.
        // SAFETY: getuid cannot fail.
        let me = unsafe { libc::getuid() };
        if !input::greeter() && sessions::running().iter().any(|s| s.uid != me) {
            app.lock_screen(0);
        }
        // Another session owned the output. Start over with a mode set and a full redraw.
        self.pipes.iter_mut().for_each(Pipe::restart);
        self.recheck = true;
        app.resume_input();
        app.dirty = true;
        eprintln!("Seat resumed");
        Ok(())
    }
    /// Give every pointer the chosen preferences and say which kinds are there.
    pub fn configure_input(&mut self, pointing: &mut devices::Pointing) {
        pointing.trackpad = false;
        pointing.mouse = false;
        for device in &mut self.devices {
            pointing.trackpad |= devices::is_trackpad(device);
            pointing.mouse |= devices::is_mouse(device);
            devices::apply(&pointing.config, device);
        }
    }
    /// Look at what is connected and use the layout saved for it.
    /// Returns whether the picture must be drawn again.
    fn follow_outputs(&mut self) -> Result<bool> {
        let res = self.card.resource_handles()?;
        let found = connected(&self.card, &res);
        let usable: Vec<_> = found
            .iter()
            .filter(|c| !self.refused.contains(&c.handle()))
            .cloned()
            .collect();
        let displays = describe(&self.card, &usable);
        let same = displays.len() == self.connected.len()
            && displays.iter().all(|d| {
                let old = self.connected.iter().find(|o| o.key == d.key);
                old.is_some_and(|o| o.label == d.label && o.modes == d.modes)
            });
        self.found = found;
        if same {
            return Ok(false);
        }
        self.connected = displays;
        self.news = true;
        let layout = select(&self.connected).unwrap_or_default();
        if layout.is_empty() {
            eprintln!("No display connected");
            // Draw nothing meanwhile. The driver also finds a returning display more
            // reliably once the old picture is gone.
            for pipe in std::mem::take(&mut self.pipes) {
                self.retire(pipe);
            }
            self.layout.clear();
            return Ok(false);
        }
        self.settle(layout)?;
        Ok(true)
    }
    /// Apply a layout. When a display cannot be prepared, go on with the others.
    fn settle(&mut self, mut layout: Vec<outputs::Part>) -> Result<()> {
        loop {
            let Err((name, e)) = self.configure(&layout) else {
                return Ok(());
            };
            eprintln!("Display {name} not used: {e}");
            layout.retain(|p| p.name != name);
            layout = outputs::arrange(&layout, &self.connected).ok_or("No usable display")?;
        }
    }
    /// Prepare every display of a layout, or none. The next presentation sets the modes.
    fn configure(
        &mut self,
        layout: &[outputs::Part],
    ) -> std::result::Result<(), (String, Box<dyn std::error::Error>)> {
        struct Plan {
            index: usize,
            mode: kms::Mode,
            crtc: kms::crtc::Handle,
            buffers: Option<[Scanout; 2]>,
        }
        let mut plans: Vec<Plan> = vec![];
        for part in layout {
            let prepare = || -> Result<Plan> {
                let index = self
                    .found
                    .iter()
                    .position(|c| c.to_string() == part.name)
                    .ok_or("Display not connected")?;
                let con = &self.found[index];
                let mode = find(con, &part.setting).ok_or("Mode not available")?;
                let taken: Vec<_> = plans.iter().map(|p| p.crtc).collect();
                let old = self.pipes.iter().find(|p| p.connector == con.handle());
                let crtc = match old.filter(|p| !taken.contains(&p.crtc)) {
                    Some(p) => p.crtc,
                    None => {
                        let res = self.card.resource_handles()?;
                        // Leave the others where they are if there is a choice.
                        let mut used = taken.clone();
                        used.extend(self.pipes.iter().map(|p| p.crtc));
                        crtc_for(&self.card, &res, con, &used)
                            .or_else(|| crtc_for(&self.card, &res, con, &taken))
                            .ok_or("No free CRTC")?
                    }
                };
                let buffers = match old {
                    Some(p) if p.mode.size() == mode.size() => None,
                    _ => Some(allocate(&self.card, &self.gbm, mode.size())?),
                };
                Ok(Plan {
                    index,
                    mode,
                    crtc,
                    buffers,
                })
            };
            match prepare() {
                Ok(plan) => plans.push(plan),
                Err(e) => {
                    for b in plans.into_iter().filter_map(|p| p.buffers).flatten() {
                        let _ = self.card.destroy_framebuffer(b.fb);
                    }
                    return Err((part.name.clone(), e));
                }
            }
        }
        let mut old = std::mem::take(&mut self.pipes);
        for plan in plans {
            let con = &self.found[plan.index];
            let pipe = match old.iter().position(|p| p.connector == con.handle()) {
                Some(i) => {
                    let mut pipe = old.remove(i);
                    if let Some(buffers) = plan.buffers {
                        pipe.retired
                            .extend(std::mem::replace(&mut pipe.buffers, buffers));
                    }
                    if (pipe.crtc, pipe.mode) != (plan.crtc, plan.mode) || pipe.key != key(con) {
                        pipe.restart();
                    }
                    pipe.key = key(con);
                    pipe.crtc = plan.crtc;
                    pipe.mode = plan.mode;
                    pipe
                }
                None => Pipe {
                    connector: con.handle(),
                    key: key(con),
                    crtc: plan.crtc,
                    mode: plan.mode,
                    buffers: plan.buffers.unwrap(),
                    retired: vec![],
                    frames: 0,
                    pending: false,
                    submitted: Instant::now(),
                },
            };
            eprintln!(
                "KMS {con} {:?} @ {} Hz",
                pipe.mode.size(),
                pipe.mode.vrefresh()
            );
            self.pipes.push(pipe);
        }
        for pipe in old {
            self.retire(pipe);
        }
        self.layout = layout.to_vec();
        self.news = true;
        Ok(())
    }
    /// Turn off a display that is no longer in use.
    fn retire(&self, pipe: Pipe) {
        if !self.pipes.iter().any(|p| p.crtc == pipe.crtc) {
            let _ = self.card.set_crtc(pipe.crtc, None, (0, 0), &[], None);
        }
        for b in pipe.buffers.into_iter().chain(pipe.retired) {
            let _ = self.card.destroy_framebuffer(b.fb);
        }
    }
    /// The driver refused a picture. Try the display's own mode, then go on without it.
    fn fall_back(&mut self, index: usize) -> Result<()> {
        let pipe = &self.pipes[index];
        let handle = pipe.connector;
        let own = self.found.iter().find(|c| c.handle() == handle);
        let own = own.and_then(|c| {
            let i = display::choose(c.modes().iter().map(candidate), None, None)?;
            Some(c.modes()[i])
        });
        if let Some(own) = own.filter(|m| *m != pipe.mode) {
            let mut layout = self.layout.clone();
            let now = candidate(&own);
            layout[index].setting = outputs::Setting {
                size: now.size,
                mhz: now.mhz,
                scale: None,
            };
            let layout = outputs::arrange(&layout, &self.connected).ok_or("No usable display")?;
            return self.settle(layout);
        }
        self.refused.push(handle);
        self.follow_outputs()?;
        if self.pipes.is_empty() {
            return Err("No display accepts a picture".into());
        }
        Ok(())
    }
    pub fn dispatch(&mut self, poll: &[libc::pollfd], app: &mut App, time: u32) -> Result<()> {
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
            return Ok(());
        }
        if poll[4].revents != 0 {
            self.recheck |= self.hotplug.take()?;
        }
        if std::mem::take(&mut self.recheck) {
            self.refused.clear();
            app.dirty |= self.follow_outputs()?;
        }
        if poll[3].revents != 0
            && !app.activity(time)
            && let Some(r) = self.remote.as_mut()
        {
            let size = self.pipes.first().map_or((1, 1), |p| p.mode.size());
            r.dispatch(app, size, time);
        }
        if poll[2].revents != 0 {
            self.flips()?;
        }
        if poll[1].revents != 0 {
            self.input.dispatch()?;
            for event in &mut self.input {
                match event {
                    Event::Device(e) => {
                        if matches!(e, ::input::event::DeviceEvent::Removed(_)) {
                            app.media = Default::default();
                        }
                        app.pointing.changed |= follow_device(&mut self.devices, e);
                    }
                    Event::Pointer(_) | Event::Gesture(_) if app.activity(time) => (),
                    Event::Gesture(g) if app.lock.is_none() => {
                        if let Some(g) = gesture(g) {
                            app.gesture(g, time);
                        }
                    }
                    Event::Keyboard(KeyboardEvent::Key(k)) => {
                        let pressed = k.key_state() == KeyState::Pressed;
                        if app.key_activity(k.key() + 8, pressed, time) {
                            continue;
                        }
                        if let Some(lock) = app.lock.as_mut() {
                            lock.key(k.key() + 8, pressed);
                        } else if let Some(vt) = app.key(k.key() + 8, pressed, time) {
                            app.leave = Some(vt);
                        }
                    }
                    Event::Pointer(p) if app.lock.is_some() => match p {
                        PointerEvent::Motion(m) => {
                            app.move_pointer(m.dx(), m.dy());
                            app.dirty = true;
                        }
                        PointerEvent::Button(b)
                            if b.button() == 272 && b.button_state() == ButtonState::Pressed =>
                        {
                            app.lock_click()
                        }
                        _ => (),
                    },
                    Event::Pointer(p) => {
                        let mut mask = app.buttons;
                        match p {
                            PointerEvent::Motion(m) => app.move_pointer(m.dx(), m.dy()),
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
                            PointerEvent::ScrollWheel(a) => {
                                let mut s = scroll(&a, AxisSource::Wheel);
                                let steps = |axis| {
                                    if a.has_axis(axis) {
                                        a.scroll_value_v120(axis).round() as i32
                                    } else {
                                        0
                                    }
                                };
                                s.v120 = Some((steps(Axis::Horizontal), steps(Axis::Vertical)));
                                s.stop = (false, false);
                                app.scroll(s, time);
                                continue;
                            }
                            PointerEvent::ScrollFinger(a) => {
                                app.scroll(scroll(&a, AxisSource::Finger), time);
                                continue;
                            }
                            PointerEvent::ScrollContinuous(a) => {
                                app.scroll(scroll(&a, AxisSource::Continuous), time);
                                continue;
                            }
                            _ => continue,
                        }
                        let at = app.pointer;
                        app.mouse(at, mask, time);
                        app.dirty = true;
                    }
                    _ => {}
                }
            }
        }
        // Switching consoles may already have delivered the loss.
        self.follow_seat(app, time)?;
        Ok(())
    }
    fn flips(&mut self) -> std::io::Result<()> {
        for event in self.card.receive_events()? {
            let kms::Event::PageFlip(flip) = event else {
                continue;
            };
            let Some(pipe) = self.pipes.iter_mut().find(|p| p.crtc == flip.crtc) else {
                continue;
            };
            if self.trace {
                eprintln!(
                    "flip {} {} {}",
                    flip.frame,
                    flip.duration.as_micros(),
                    pipe.submitted.elapsed().as_micros()
                );
            }
            if pipe.frames == 2 {
                eprintln!("KMS flip confirmed");
            }
            pipe.pending = false;
        }
        Ok(())
    }
    /// Displays are numbered as in the layout.
    pub fn ready(&self, index: usize) -> bool {
        !self.paused && !self.resting && self.pipes.get(index).is_some_and(|p| !p.pending)
    }
    pub fn away(&self) -> bool {
        self.paused
    }
    pub fn show_console(&mut self, vt: i32) {
        if let Err(e) = self.seat.borrow_mut().switch_session(vt) {
            eprintln!("Console {vt} unavailable: {e}");
        }
    }
    /// Turn the displays off or on again. Drawing sets their modes as after another session.
    pub fn rest(&mut self, resting: bool) -> Result<()> {
        if self.paused {
            return Ok(());
        }
        self.resting = resting;
        // A picture on its way has to arrive first.
        if resting && !self.off && self.pipes.iter().all(|p| !p.pending) {
            for pipe in &mut self.pipes {
                self.card.set_crtc(pipe.crtc, None, (0, 0), &[], None)?;
                pipe.restart();
            }
            eprintln!("Displays off");
            self.off = true;
        } else if !resting && std::mem::take(&mut self.off) {
            eprintln!("Displays on");
        }
        Ok(())
    }
    /// The next presentation sets the mode. Earlier buffer contents no longer count.
    #[cfg(feature = "vulkan-lab")]
    pub fn starting(&self) -> bool {
        self.pipes[0].frames == 0
    }
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn age(&self, index: usize) -> usize {
        if self.pipes[index].frames < 2 { 0 } else { 2 }
    }
    pub fn back(&mut self, index: usize) -> &mut Dmabuf {
        let pipe = &mut self.pipes[index];
        &mut pipe.buffers[pipe.frames % 2].dma
    }
    /// The last picture finished for a display.
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn front(&self, index: usize) -> Option<Dmabuf> {
        let pipe = &self.pipes[index];
        let last = pipe.frames.checked_sub(1)?;
        Some(pipe.buffers[last % 2].dma.clone())
    }
    /// Returns false if the output was not ours or changed. The caller must draw again.
    pub fn present(&mut self, index: usize) -> Result<bool> {
        match self.submit(index) {
            Ok(()) => Ok(true),
            // The kernel can revoke DRM master before the seat provider tells us.
            Err(e) if matches!(e.raw_os_error(), Some(libc::EACCES | libc::EBUSY)) => {
                if self.pipes[index].frames != 0 {
                    eprintln!("Output unavailable, retrying: {e}");
                }
                self.pipes[index].restart();
                Ok(false)
            }
            Err(e) => {
                eprintln!("The display refused the picture: {e}");
                self.fall_back(index)?;
                Ok(false)
            }
        }
    }
    /// Turn off the displays we do not draw on. They would keep the last console picture.
    fn blank_others(&self) -> std::io::Result<()> {
        for &crtc in self.card.resource_handles()?.crtcs() {
            if !self.pipes.iter().any(|p| p.crtc == crtc)
                && self.card.get_crtc(crtc)?.mode().is_some()
            {
                self.card.set_crtc(crtc, None, (0, 0), &[], None)?;
            }
        }
        Ok(())
    }
    fn submit(&mut self, index: usize) -> std::io::Result<()> {
        let pipe = &self.pipes[index];
        let fb = pipe.buffers[pipe.frames % 2].fb;
        if pipe.frames == 0 {
            // We draw our own pointer. Drop any hardware cursor left by another session.
            #[allow(deprecated)]
            let _ = self
                .card
                .set_cursor(pipe.crtc, None::<&kms::dumbbuffer::DumbBuffer>);
            self.blank_others()?;
            self.card.set_crtc(
                pipe.crtc,
                Some(fb),
                (0, 0),
                &[pipe.connector],
                Some(pipe.mode),
            )?;
            // The mode set waited for earlier flips. Their events must not match a new one.
            while self.card.readable() {
                self.flips()?;
            }
            let pipe = &mut self.pipes[index];
            pipe.pending = false;
            for old in pipe.retired.drain(..) {
                let _ = self.card.destroy_framebuffer(old.fb);
            }
            eprintln!("KMS active");
        } else {
            self.card
                .page_flip(pipe.crtc, fb, kms::PageFlipFlags::EVENT, None)?;
            let pipe = &mut self.pipes[index];
            pipe.submitted = Instant::now();
            pipe.pending = true;
        }
        self.pipes[index].frames += 1;
        Ok(())
    }
}

impl outputs::Screen for Monitor {
    fn connected(&self) -> &[outputs::Connected] {
        &self.connected
    }
    fn layout(&self) -> &[outputs::Part] {
        &self.layout
    }
    fn apply(&mut self, layout: Vec<outputs::Part>) -> Result<()> {
        self.configure(&layout)
            .map_err(|(name, e)| format!("{name}: {e}").into())
    }
    fn take_news(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }
}

/// Keeps the list of pointers. Returns whether it changed.
fn follow_device(devices: &mut Vec<::input::Device>, event: DeviceEvent) -> bool {
    let pointer = |d: &::input::Device| {
        devices::is_trackpad(d) || devices::is_mouse(d)
    };
    match event {
        DeviceEvent::Added(e) => {
            let device = e.device();
            let found = pointer(&device);
            if found {
                devices.push(device);
            }
            found
        }
        DeviceEvent::Removed(e) => {
            let device = e.device();
            let before = devices.len();
            devices.retain(|d| *d != device);
            devices.len() != before
        }
        _ => false,
    }
}
/// An axis that is there with no movement means the fingers left it.
fn scroll(event: &impl PointerScrollEvent, source: AxisSource) -> gestures::Scroll {
    let read = |axis| {
        if event.has_axis(axis) {
            let value = event.scroll_value(axis);
            (value, value == 0.)
        } else {
            (0., false)
        }
    };
    let (x, stop_x) = read(Axis::Horizontal);
    let (y, stop_y) = read(Axis::Vertical);
    gestures::Scroll {
        source,
        amount: (x, y),
        v120: None,
        stop: (stop_x, stop_y),
    }
}
fn gesture(event: GestureEvent) -> Option<gestures::Gesture> {
    use gestures::Gesture;
    let fingers = |n: i32| n.max(0) as u32;
    Some(match event {
        GestureEvent::Swipe(GestureSwipeEvent::Begin(e)) => {
            Gesture::SwipeBegin(fingers(e.finger_count()))
        }
        GestureEvent::Swipe(GestureSwipeEvent::Update(e)) => Gesture::SwipeUpdate(e.dx(), e.dy()),
        GestureEvent::Swipe(GestureSwipeEvent::End(e)) => Gesture::SwipeEnd(e.cancelled()),
        GestureEvent::Pinch(GesturePinchEvent::Begin(e)) => {
            Gesture::PinchBegin(fingers(e.finger_count()))
        }
        GestureEvent::Pinch(GesturePinchEvent::Update(e)) => Gesture::PinchUpdate {
            delta: (e.dx(), e.dy()),
            scale: e.scale(),
            rotation: e.angle_delta(),
        },
        GestureEvent::Pinch(GesturePinchEvent::End(e)) => Gesture::PinchEnd(e.cancelled()),
        GestureEvent::Hold(GestureHoldEvent::Begin(e)) => {
            Gesture::HoldBegin(fingers(e.finger_count()))
        }
        GestureEvent::Hold(GestureHoldEvent::End(e)) => Gesture::HoldEnd(e.cancelled()),
        _ => return None,
    })
}
#[cfg(test)]
#[path = "uinput_test.rs"]
mod uinput_test;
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
