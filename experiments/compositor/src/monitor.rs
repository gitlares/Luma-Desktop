//! Single-screen Magnolia laboratory. libseat manages access to DRM and input devices.
//! Losing the seat ends the demonstration. Never open evdev devices out of session.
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
struct Card(OwnedFd);
impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl drm::Device for Card {}
impl Device for Card {}

struct Scanout {
    fb: kms::framebuffer::Handle,
    dma: Dmabuf,
    _bo: GbmBuffer,
}

pub struct Monitor {
    seat: SeatHandle,
    enabled: Rc<Cell<bool>>,
    input: Libinput,
    card: Card,
    connector: kms::connector::Handle,
    crtc: kms::crtc::Handle,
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

fn active_seat() -> Result<(libseat::Seat, Rc<Cell<bool>>)> {
    if unsafe { libc::geteuid() } == 0 || std::env::var_os("LUMA_PREVIEW").is_some() {
        return Err("Monitor requires an unprivileged user and no remote viewer".into());
    }
    let enabled = Rc::new(Cell::new(false));
    let active = enabled.clone();
    let mut seat = libseat::Seat::open(move |s, e| match e {
        libseat::SeatEvent::Enable => active.set(true),
        libseat::SeatEvent::Disable => {
            active.set(false);
            let _ = s.disable();
        }
    })?;
    for _ in 0..40 {
        if enabled.get() {
            break;
        }
        seat.dispatch(250)?;
    }
    if !enabled.get() {
        return Err("Inactive seat".into());
    }

    Ok((seat, enabled))
}

fn select(card: &Card, res: &kms::ResourceHandles) -> Result<(kms::connector::Info, kms::Mode)> {
    use kms::connector::{Interface, State};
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
    outputs.sort_by_key(|(c, _)| {
        !matches!(
            c.interface(),
            Interface::EmbeddedDisplayPort | Interface::LVDS | Interface::DSI
        )
    });
    outputs
        .into_iter()
        .next()
        .ok_or_else(|| "No connected output supports the requested mode".into())
}

// Probe with the session's own permissions before the launcher sizes the wallpaper.
pub fn probe() -> Result<()> {
    let (mut seat, _enabled) = active_seat()?;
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
            use kms::connector::Interface;
            let internal = matches!(
                con.interface(),
                Interface::EmbeddedDisplayPort | Interface::LVDS | Interface::DSI
            );
            options.push((!internal, render, mode.size()));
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
        let (mut seat, enabled) = active_seat()?;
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
        let crtc = con
            .encoders()
            .iter()
            .filter_map(|&e| card.get_encoder(e).ok())
            .find_map(|e| {
                e.crtc()
                    .or_else(|| res.filter_crtcs(e.possible_crtcs()).first().copied())
            })
            .ok_or("No CRTC")?;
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
            enabled,
            input,
            card,
            connector: con.handle(),
            crtc,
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
    pub fn fds(&mut self) -> Result<[i32; 4]> {
        Ok([
            self.seat.borrow_mut().get_fd()?.as_raw_fd(),
            self.input.as_fd().as_raw_fd(),
            self.card.as_fd().as_raw_fd(),
            self.remote.as_ref().map_or(-1, |r| r.fd()),
        ])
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
        if !self.enabled.get() {
            return Ok(false);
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
                        if k.key() == 88 && pressed {
                            return Ok(false);
                        } // F12
                        app.key(k.key() + 8, pressed, time)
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
        Ok(true)
    }
    pub fn ready(&self) -> bool {
        !self.pending
    }
    #[cfg(not(feature = "vulkan-lab"))]
    pub fn age(&self) -> usize {
        if self.frames < 2 { 0 } else { 2 }
    }
    pub fn back(&mut self) -> &mut Dmabuf {
        &mut self.buffers[self.frames % 2].dma
    }
    pub fn present(&mut self) -> Result<()> {
        let fb = self.buffers[self.frames % 2].fb;
        if self.frames == 0 {
            self.card.set_crtc(
                self.crtc,
                Some(fb),
                (0, 0),
                &[self.connector],
                Some(self.mode),
            )?;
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
