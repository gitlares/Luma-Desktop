//! Luma Wayland compositor. Virtual by default, opt-in direct output in the lab.
use smithay::{
    backend::{
        allocator::{Fourcc, dmabuf::Dmabuf},
        renderer::utils::on_commit_buffer_handler,
    },
    delegate_compositor, delegate_data_device, delegate_dmabuf, delegate_fractional_scale,
    delegate_layer_shell, delegate_output, delegate_seat, delegate_shm, delegate_viewporter,
    delegate_xdg_shell,
    desktop::{
        LayerSurface, PopupKind, PopupManager, Space, Window, WindowSurfaceType,
        layer_map_for_output,
    },
    input::{
        Seat, SeatHandler, SeatState,
        keyboard::{FilterResult, XkbConfig},
    },
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::{
            Client, Display, DisplayHandle, ListeningSocket, Resource,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::{wl_buffer, wl_output::WlOutput, wl_seat, wl_surface::WlSurface},
        },
    },
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Serial, Transform},
    wayland::{
        buffer::BufferHandler,
        compositor::{CompositorClientState, CompositorHandler, CompositorState, with_states},
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        fractional_scale::{
            FractionalScaleHandler, FractionalScaleManagerState, with_fractional_scale,
        },
        output::{OutputHandler, OutputManagerState},
        selection::{
            SelectionHandler,
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
            },
        },
        shell::{
            wlr_layer::{
                Layer, LayerSurface as ProtocolLayer, WlrLayerShellHandler, WlrLayerShellState,
            },
            xdg::{
                PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
                XdgToplevelSurfaceData,
            },
        },
        shm::{ShmHandler, ShmState},
        viewporter::ViewporterState,
    },
};
#[cfg(not(feature = "vulkan-lab"))]
use smithay::{
    backend::{
        egl::{EGLContext, EGLDevice, EGLDisplay},
        renderer::{
            Bind, ExportMem, ImportDma, Offscreen,
            damage::OutputDamageTracker,
            element::surface::WaylandSurfaceRenderElement,
            gles::{GlesRenderbuffer, GlesRenderer, GlesTexture},
        },
    },
    desktop::space::{SpaceRenderElements, space_render_elements},
};
use std::os::fd::AsFd;
use std::{
    os::unix::{
        io::{AsRawFd, OwnedFd},
        net::UnixDatagram,
    },
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
mod cursor;
mod delegates;
mod dialogs;
mod input;
#[cfg(feature = "menu-lab")]
mod menu;
mod workspaces;
use workspaces::{Desktops, Workspace};
mod display;
#[path = "../../dock_layout.rs"]
mod dock_layout;
#[cfg(not(feature = "vulkan-lab"))]
mod effects;
#[cfg(feature = "monitor")]
mod hotplug;
mod mode;
#[cfg(feature = "monitor")]
mod monitor;
#[cfg(not(feature = "vulkan-lab"))]
mod preview;
#[cfg(feature = "monitor")]
mod remote;
#[path = "../../surfaces.rs"]
mod surfaces;
#[cfg(feature = "vulkan-lab")]
mod vulkan;
mod wallpaper;
#[cfg(not(feature = "vulkan-lab"))]
#[path = "../../wallpapers.rs"]
mod wallpapers;
#[cfg(not(feature = "vulkan-lab"))]
use smithay::backend::renderer::element::texture::{TextureRenderBuffer, TextureRenderElement};
#[cfg(not(feature = "vulkan-lab"))]
use smithay::backend::renderer::element::{
    Kind, memory::MemoryRenderBufferRenderElement, utils::RescaleRenderElement,
};
#[cfg(not(feature = "vulkan-lab"))]
use smithay::backend::renderer::gles::element::{PixelShaderElement, TextureShaderElement};
#[cfg(not(feature = "vulkan-lab"))]
type Scene = SpaceRenderElements<GlesRenderer, WaylandSurfaceRenderElement<GlesRenderer>>;
#[cfg(not(feature = "vulkan-lab"))]
smithay::backend::renderer::element::render_elements! {
    Draw<='a, GlesRenderer>;
    Shadow=PixelShaderElement,
    Glass=&'a TextureShaderElement,
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Enlarged=RescaleRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    Pointer=MemoryRenderBufferRenderElement<GlesRenderer>,
    Desktop=Scene,
    Wallpaper=TextureRenderElement<GlesTexture>,
}
use delegates::ClientState;
type Pt = Point<i32, Logical>;
type Result<T, E = Box<dyn std::error::Error>> = std::result::Result<T, E>;
struct App {
    dh: DisplayHandle,
    compositor_state: CompositorState,
    xdg: XdgShellState,
    shm_state: ShmState,
    seat_state: SeatState<Self>,
    data_device_state: DataDeviceState,
    seat: Seat<Self>,
    layers: WlrLayerShellState,
    dma: DmabufState,
    effects: mode::Mode,
    #[cfg(not(feature = "vulkan-lab"))]
    renderer: GlesRenderer,
    output: Output,
    scale: f64,
    current: Workspace,
    desktops: Desktops,
    runtime: PathBuf,
    sender: UnixDatagram,
    popups: PopupManager,
    dirty: bool,
    pointer: Point<f64, Logical>,
    cursor: cursor::Cursor,
    drag: Option<(Window, Pt)>,
    move_button: bool,
    buttons: u8,
    down: Vec<u32>,
    cycle: Option<input::Cycle<Window>>,
}
fn top(w: &Window) -> &ToplevelSurface {
    w.toplevel().expect("native Wayland windows only")
}
fn app_id(w: &Window) -> String {
    with_states(top(w).wl_surface(), |s| {
        s.data_map
            .get::<XdgToplevelSurfaceData>()
            .and_then(|v| v.lock().ok()?.app_id.clone())
            .unwrap_or_default()
    })
}
/// Set while a window shows content. Starting and withdrawn windows never own the keyboard.
struct Shown(std::cell::Cell<bool>);
fn shown(w: &Window) -> bool {
    w.user_data().get::<Shown>().is_some_and(|s| s.0.get())
}
/// Updates the mark after a commit and returns whether it changed.
fn refresh_shown(w: &Window) -> bool {
    use smithay::backend::renderer::utils::with_renderer_surface_state;
    let now = with_renderer_surface_state(top(w).wl_surface(), |s| s.buffer().is_some());
    let now = now.unwrap_or(false);
    w.user_data()
        .insert_if_missing(|| Shown(std::cell::Cell::new(false)));
    w.user_data().get::<Shown>().unwrap().0.replace(now) != now
}
impl App {
    fn find(&self, s: &WlSurface) -> Option<Window> {
        self.current
            .space
            .elements()
            .find(|w| top(w).wl_surface() == s)
            .cloned()
    }
    fn front(&self) -> Option<Window> {
        self.current.front()
    }
    fn focus(&mut self, window: Option<Window>) {
        // A starting window takes focus by itself once it has something to show.
        if window.as_ref().is_some_and(|w| !shown(w)) {
            return;
        }
        let window = window.map(|w| self.current.target(&w));
        self.cancel_cycle();
        if window != self.front() || window.is_none() {
            self.dismiss_popups();
        }
        if let Some((full, _, _)) = self.current.full.clone() {
            let over = |w: &Window| *w == full || dialogs::belongs(w, &full);
            if !window.as_ref().is_some_and(over) {
                self.fullscreen(full, false)
            }
        }
        if let Some(w) = &window {
            self.current.raise(w)
        }
        self.current.active = window.clone();
        for w in self.current.space.elements() {
            top(w).send_pending_configure();
        }
        self.seat.get_keyboard().unwrap().set_focus(
            self,
            window.map(|w| top(&w).wl_surface().clone()),
            SERIAL_COUNTER.next_serial(),
        );
        self.publish();
        self.dirty = true;
    }
    fn committed(&mut self, s: &WlSurface) {
        if self.inactive_commit(s) {
            return;
        }
        self.dirty = true;
        self.popups.commit(s);
        if let Some(w) = self.find(s) {
            w.on_commit();
            if !top(&w).is_initial_configure_sent() {
                top(&w).send_configure();
            }
            if refresh_shown(&w) {
                if shown(&w) {
                    self.current.place(&w, self.extent());
                    self.focus(Some(w))
                } else {
                    w.set_activated(false);
                    self.focus(self.front());
                    self.refresh_pointer();
                }
            }
        }
        if let Some(PopupKind::Xdg(p)) = self.popups.find_popup(s) {
            if !p.is_initial_configure_sent() {
                let _ = p.send_configure();
            }
        }
        let mut map = layer_map_for_output(&self.output);
        if map.layers().any(|l| l.wl_surface() == s) {
            map.arrange();
            if let Some(l) = map.layers().find(|l| l.wl_surface() == s) {
                l.layer_surface().send_pending_configure();
            }
        }
    }
    fn position_popup(&self, s: &PopupSurface, p: PositionerState) {
        use smithay::desktop::{find_popup_root_surface, get_popup_toplevel_coords};
        let popup = PopupKind::Xdg(s.clone());
        let origin = find_popup_root_surface(&popup)
            .ok()
            .and_then(|r| self.find(&r))
            .and_then(|w| self.current.space.element_location(&w))
            .map(|pos| pos + get_popup_toplevel_coords(&popup));
        let geometry = match origin {
            Some(pos) => p.get_unconstrained_geometry(Rectangle::new(
                (0 - pos.x, 0 - pos.y).into(),
                self.extent(),
            )),
            None => p.get_geometry(),
        };
        s.with_pending_state(|state| {
            state.positioner = p;
            state.geometry = geometry;
        });
    }
    fn extent(&self) -> smithay::utils::Size<i32, Logical> {
        self.output
            .current_mode()
            .unwrap()
            .size
            .to_f64()
            .to_logical(self.scale)
            .to_i32_round()
    }
    fn fullscreen(&mut self, w: Window, on: bool) {
        if on && self.current.full.is_none() {
            let Some(loc) = self.current.space.element_location(&w) else {
                return;
            };
            self.current.full = Some((w.clone(), loc, w.geometry().size));
            let size = self.extent();
            top(&w).with_pending_state(|s| {
                s.size = Some(size);
                s.states.set(xdg_toplevel::State::Fullscreen);
            });
            self.current.space.map_element(w.clone(), (0, 0), true);
            self.current.raise(&w);
        } else if !on && self.current.full.as_ref().is_some_and(|a| a.0 == w) {
            let (_, loc, size) = self.current.full.take().unwrap();
            top(&w).with_pending_state(|s| {
                s.size = Some(size);
                s.states.unset(xdg_toplevel::State::Fullscreen);
            });
            self.current.space.map_element(w.clone(), loc, true);
            self.current.raise(&w);
        }
        top(&w).send_configure();
        self.dirty = true;
    }
    fn toggle_fullscreen(&mut self, w: Window) {
        let next = match self.current.full.clone() {
            Some((full, _, _)) => {
                let front = self.front();
                self.fullscreen(full, false);
                front
            }
            None => {
                self.fullscreen(self.current.owner(&w), true);
                Some(w)
            }
        };
        self.focus(next);
    }
    fn hide(&mut self, w: Window) {
        if let Some((full, _, _)) = self.current.full.clone() {
            self.fullscreen(full, false)
        }
        let group = self.current.group(&w);
        for w in &group {
            let Some(p) = self.current.space.element_location(w) else {
                continue;
            };
            self.current.space.unmap_elem(w);
            w.set_activated(false);
            top(w).send_pending_configure();
            self.current.hidden.push((w.clone(), p));
        }
        if !group.is_empty() {
            self.focus(self.front());
        }
    }
    fn restore(&mut self, index: usize) {
        let w = self.current.hidden[index].0.clone();
        let (group, rest) = std::mem::take(&mut self.current.hidden)
            .into_iter()
            .partition(|(o, _)| dialogs::same_group(o, &w));
        self.current.hidden = rest;
        let mut last = w;
        for (w, p) in group {
            self.current.space.map_element(w.clone(), p, false);
            last = w;
        }
        self.focus(Some(last));
    }
    fn control(&mut self, verb: &str) {
        if self.cursor_command(verb) || self.desktop_command(verb) {
            return;
        }
        let target = self
            .current
            .space
            .elements()
            .find(|w| app_id(w) == "org.luma.Notes")
            .cloned();
        if let Some(w) = target {
            match verb {
                "hide" => self.hide(w),
                "full" => self.toggle_fullscreen(w),
                "close" => top(&w).send_close(),
                _ => (),
            }
        }
    }
}

impl XdgShellHandler for App {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg
    }
    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let win = Window::new_wayland_window(surface);
        self.current.space.map_element(win, (42, 70), false);
    }
    fn app_id_changed(&mut self, s: ToplevelSurface) {
        if let Some(w) = self.find(s.wl_surface()) {
            let size = self.extent();
            let pos = match app_id(&w).as_str() {
                "org.luma.Notes" => (((size.w - 844) / 2).max(0), ((size.h - 556) / 2).max(surfaces::BAR)),
                "org.luma.Settings" => (
                    ((size.w - surfaces::WIDTH) / 2).max(0),
                    ((size.h - surfaces::settings_height(size.h)) / 2).max(surfaces::BAR),
                ),
                "org.luma.Applications" => (
                    ((size.w - surfaces::APP_WIDTH) / 2).max(0),
                    ((size.h - surfaces::app_height(size.h)) / 2).max(surfaces::BAR),
                ),
                "org.luma.Finder" => (((size.w - 842) / 2).max(0), ((size.h - 528) / 2).max(surfaces::BAR)),
                "org.luma.About" | "org.luma.Alert" => {
                    let (w, h) = if app_id(&w) == "org.luma.About" {
                        surfaces::ABOUT
                    } else {
                        surfaces::ALERT
                    };
                    // Slightly above the middle, where macOS places alerts.
                    ((size.w - w) / 2, ((size.h - h) * 2 / 5).max(surfaces::BAR))
                }
                "org.gnome.Calculator" => ((size.w - 400).max(0), 46),
                _ => {
                    self.publish();
                    return;
                }
            };
            if self.current.space.element_location(&w) == Some((42, 70).into())
                && (!shown(&w) || self.front().as_ref() == Some(&w))
            {
                let active = shown(&w);
                self.current.space.map_element(w, pos, active);
                self.publish();
            }
        }
    }
    fn parent_changed(&mut self, s: ToplevelSurface) {
        self.adopt(&s);
    }
    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.forget_inactive(&surface);
        if let Some(w) = self.find(surface.wl_surface()) {
            self.current.space.unmap_elem(&w);
            if self.current.full.as_ref().is_some_and(|f| f.0 == w) {
                self.current.full = None
            }
            self.focus(self.front());
        }
        self.current.hidden.retain(|(w, _)| top(w) != &surface);
        self.publish();
        if self.drag.as_ref().is_some_and(|(w, _)| top(w) == &surface) {
            self.drag = None;
        }
        self.dirty = true;
    }
    fn move_request(&mut self, s: ToplevelSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let ptr = self.seat.get_pointer().unwrap();
        if !self.seat.owns(&seat)
            || self.current.full.is_some()
            || !ptr.has_grab(serial)
            || self.desktops.grab.is_some()
            || self.buttons & 1 == 0
        {
            return;
        }
        let Some(start) = ptr.grab_start_data() else {
            return;
        };
        let Some((mut origin, _)) = start.focus else {
            return;
        };
        // A decoration may live on a subsurface. Never move a sibling toplevel.
        while let Some(parent) = smithay::wayland::compositor::get_parent(&origin) {
            origin = parent;
        }
        if start.button == 272
            && origin == *s.wl_surface()
            && let Some(w) = self.find(&origin)
        {
            self.begin_move(w, start.location.to_i32_round());
        }
    }
    fn fullscreen_request(&mut self, s: ToplevelSurface, _: Option<WlOutput>) {
        if let Some(w) = self.find(s.wl_surface()) {
            self.focus(Some(w.clone()));
            self.fullscreen(w, true)
        }
    }
    fn unfullscreen_request(&mut self, s: ToplevelSurface) {
        if let Some(w) = self.find(s.wl_surface()) {
            self.fullscreen(w, false)
        }
    }
    fn minimize_request(&mut self, s: ToplevelSurface) {
        if let Some(w) = self.find(s.wl_surface()) {
            self.hide(w)
        }
    }
    fn new_popup(&mut self, s: PopupSurface, p: PositionerState) {
        self.position_popup(&s, p);
        let _ = self.popups.track_popup(PopupKind::Xdg(s));
    }
    fn grab(&mut self, s: PopupSurface, seat: wl_seat::WlSeat, serial: Serial) {
        use smithay::desktop::{PopupKeyboardGrab, PopupPointerGrab, find_popup_root_surface};
        use smithay::input::pointer::Focus;
        let popup = PopupKind::Xdg(s.clone());
        let Ok(root) = find_popup_root_surface(&popup) else {
            return;
        };
        let keyboard = self.seat.get_keyboard().unwrap();
        let pointer = self.seat.get_pointer().unwrap();
        let valid = self.desktops.last_press == Some(serial)
            || pointer.has_grab(serial)
            || self
                .desktops
                .grab
                .as_ref()
                .is_some_and(|g| !g.has_ended() && g.serial() == serial);
        if !self.seat.owns(&seat)
            || !valid
            || self.front().is_none_or(|w| top(&w).wl_surface() != &root)
        {
            s.send_popup_done();
            return;
        }
        if let Ok(grab) = self.popups.grab_popup(root, popup, &self.seat, serial) {
            keyboard.set_focus(self, grab.current_grab(), serial);
            keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
            pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
            self.desktops.grab = Some(grab);
        }
    }
    fn client_pong(&mut self, client: smithay::wayland::shell::xdg::ShellClient) {
        self.replied(&client);
    }
    fn popup_destroyed(&mut self, _: PopupSurface) {
        self.dirty = true;
    }
    fn reposition_request(&mut self, s: PopupSurface, p: PositionerState, token: u32) {
        self.position_popup(&s, p);
        s.send_repositioned(token);
    }
}
impl WlrLayerShellHandler for App {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layers
    }
    fn new_layer_surface(&mut self, s: ProtocolLayer, _: Option<WlOutput>, _: Layer, n: String) {
        let _ = layer_map_for_output(&self.output).map_layer(&LayerSurface::new(s, n));
    }
    fn layer_destroyed(&mut self, s: ProtocolLayer) {
        let mut map = layer_map_for_output(&self.output);
        let old = map.layers().find(|l| l.layer_surface() == &s).cloned();
        if let Some(l) = old {
            map.unmap_layer(&l)
        }
        self.dirty = true;
    }
}
impl OutputHandler for App {}
impl FractionalScaleHandler for App {
    fn new_fractional_scale(&mut self, s: WlSurface) {
        with_states(&s, |st| {
            with_fractional_scale(st, |f| f.set_preferred_scale(self.scale))
        })
    }
}
impl BufferHandler for App {
    fn buffer_destroyed(&mut self, _: &wl_buffer::WlBuffer) {}
}
impl DmabufHandler for App {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dma
    }
    fn dmabuf_imported(&mut self, _: &DmabufGlobal, buf: Dmabuf, n: ImportNotifier) {
        #[cfg(not(feature = "vulkan-lab"))]
        let accepted = self.renderer.import_dmabuf(&buf, None).is_ok();
        #[cfg(feature = "vulkan-lab")]
        let accepted = vulkan::supported(&buf);
        if accepted {
            let _ = n.successful::<Self>();
        } else {
            n.failed()
        }
    }
}
delegate_layer_shell!(App);
delegate_dmabuf!(App);
delegate_output!(App);
delegate_fractional_scale!(App);
delegate_viewporter!(App);

fn main() -> Result<()> {
    #[cfg(feature = "monitor")]
    if std::env::args().nth(1).as_deref() == Some("--probe-output") {
        return monitor::probe();
    }
    let mut display = Display::<App>::new()?;
    let dh = display.handle();
    #[cfg(feature = "menu-lab")]
    menu::register(&dh);
    let runtime = PathBuf::from(std::env::var("XDG_RUNTIME_DIR")?);
    // Confined apps may only reach wayland-N directly in the user's runtime directory.
    let listen = match std::env::var_os("LUMA_SOCKET") {
        Some(path) => ListeningSocket::bind_absolute(path.into())?,
        None => ListeningSocket::bind("wayland-luma")?,
    };
    let control = UnixDatagram::bind(runtime.join("luma-control"))?;
    control.set_nonblocking(true)?;
    let direct = std::env::var_os("LUMA_DIRECT").is_some();
    let render_path = std::env::var_os("LUMA_RENDER_NODE").map(PathBuf::from);
    #[cfg(not(feature = "vulkan-lab"))]
    #[allow(unused_variables)]
    let (mut renderer, render_node, mut monitor) = {
        let device = EGLDevice::enumerate()?
            .find(|d| {
                d.render_device_path()
                    .is_ok_and(|p| render_path.as_ref().is_none_or(|wanted| *wanted == p))
            })
            .ok_or("Missing EGL render device")?;
        let render_node = device.render_device_path()?;
        #[cfg(feature = "monitor")]
        let primary = device.drm_device_path();
        // Open the output first. Software Mesa opens the primary node and would
        // otherwise take DRM master away from the session.
        #[cfg(feature = "monitor")]
        let monitor = if direct {
            Some(monitor::Monitor::open(&primary?)?)
        } else {
            None
        };
        #[cfg(not(feature = "monitor"))]
        let monitor = ();
        // EGL owns the device for the display lifetime. All GL use stays on this thread.
        let egl = unsafe { EGLDisplay::new(device)? };
        let renderer = unsafe { GlesRenderer::new(EGLContext::new(&egl)?)? };
        (renderer, render_node, monitor)
    };
    #[cfg(feature = "vulkan-lab")]
    let (render_node, primary) = vulkan::nodes(direct, render_path)?;
    let mut dma = DmabufState::new();
    use std::os::unix::fs::MetadataExt;
    let node = std::fs::metadata(&render_node)?.rdev();
    #[cfg(not(feature = "vulkan-lab"))]
    let formats = renderer.dmabuf_formats();
    #[cfg(feature = "vulkan-lab")]
    let formats = vulkan::formats();
    let feedback = smithay::wayland::dmabuf::DmabufFeedbackBuilder::new(node, formats).build()?;
    let _global = dma.create_global_with_default_feedback::<App>(&dh, &feedback);
    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&dh, "Luma");
    let options = match std::env::var("LUMA_KEYBOARD").as_deref() {
        Ok("pc") => None,
        Ok("mac") | Err(_) => None,
        _ => return Err("unknown keyboard profile".into()),
    };
    // Empty names take the layout from XKB_DEFAULT_*, which may not exist on this system.
    let system = XkbConfig {
        options,
        ..Default::default()
    };
    if seat.add_keyboard(system, 350, 30).is_err() {
        eprintln!("The keyboard layout is not available. Using US.");
        let us = XkbConfig {
            rules: "evdev",
            model: "pc105",
            layout: "us",
            options: Some(String::new()),
            ..Default::default()
        };
        seat.add_keyboard(us, 350, 30).map_err(|_| "keyboard")?;
    }
    seat.add_pointer();
    let _outputs = OutputManagerState::new_with_xdg_output::<App>(&dh);
    let _fractional = FractionalScaleManagerState::new::<App>(&dh);
    let _viewport = ViewporterState::new::<App>(&dh);
    let _shapes = smithay::wayland::cursor_shape::CursorShapeManagerState::new::<App>(&dh);
    let _dialogs = smithay::wayland::shell::xdg::dialog::XdgDialogState::new::<App>(&dh);
    #[cfg(not(feature = "monitor"))]
    if direct {
        return Err("Rebuild with --features monitor".into());
    }
    #[cfg(feature = "vulkan-lab")]
    let mut monitor = if direct {
        Some(monitor::Monitor::open(&primary?)?)
    } else {
        None
    };

    #[cfg(feature = "monitor")]
    let physical = monitor.as_ref().map(|m| (Mode::from(m.mode), m.mm));
    #[cfg(not(feature = "monitor"))]
    let physical: Option<(Mode, (i32, i32))> = None;
    let (mode, mm) = if let Some(output) = physical {
        output
    } else {
        let size =
            display::dimensions(&std::env::var("LUMA_MODE").unwrap_or_else(|_| "1280x800".into()))?;
        (
            Mode {
                size: size.into(),
                refresh: 75000,
            },
            (340, 212),
        )
    };
    let (width, height) = (mode.size.w, mode.size.h);
    let scale: f64 = match std::env::var("LUMA_SCALE").as_deref() {
        #[cfg(feature = "monitor")]
        Ok("auto") | Err(_) if direct => display::automatic_scale((width, height), mm),
        Ok(s) => s.parse()?,
        Err(_) => 1.,
    };
    if ![1., 1.25, 1.5, 1.75, 2.].contains(&scale) {
        return Err("unknown scale".into());
    }
    let output = Output::new(
        "Luma-1".into(),
        PhysicalProperties {
            size: mm.into(),
            subpixel: Subpixel::Unknown,
            make: "Luma".into(),
            model: if direct { "Monitor" } else { "Virtual" }.into(),
        },
    );
    output.change_current_state(
        Some(mode),
        Some(Transform::Normal),
        Some(Scale::Fractional(scale)),
        Some((0, 0).into()),
    );
    let refresh_mhz = mode.refresh;
    output.set_preferred(mode);
    let _global = output.create_global::<App>(&dh);
    let mut space = Space::default();
    space.map_output(&output, (0, 0));
    #[cfg(not(feature = "vulkan-lab"))]
    let mut tracker = OutputDamageTracker::from_output(&output);
    #[cfg(not(feature = "vulkan-lab"))]
    let mut buffer: Option<GlesRenderbuffer> = if direct {
        None
    } else {
        Some(renderer.create_buffer(Fourcc::Abgr8888, (width, height).into())?)
    };
    #[cfg(not(feature = "vulkan-lab"))]
    let mut wallpaper = std::env::var_os("LUMA_BACKGROUND_RGBA")
        .map(|path| wallpaper::load(&mut renderer, &PathBuf::from(path), width, height))
        .transpose()?;
    #[cfg(not(feature = "vulkan-lab"))]
    let switchable = std::env::var_os("LUMA_WALLPAPER_TOOL").is_some() && wallpaper.is_some();
    #[cfg(not(feature = "vulkan-lab"))]
    if switchable {
        // The launcher owns this temporary staging copy in the private runtime directory.
        let _ = std::fs::remove_file(runtime.join("wall.rgba"));
    }
    #[cfg(not(feature = "vulkan-lab"))]
    let mut effects = effects::Effects::default();
    #[allow(unused_mut)]
    let mut mode =
        mode::Mode::parse(&std::env::var("LUMA_EFFECTS").unwrap_or_else(|_| "both".into()))
            .ok_or("Unknown effects mode")?;
    #[cfg(not(feature = "vulkan-lab"))]
    if let Err(e) = effects.prepare(&mut renderer, mode) {
        eprintln!("Disabling effects: {e}");
        mode = mode::Mode::parse("off").unwrap();
    }
    #[cfg(feature = "vulkan-lab")]
    let mut trial = vulkan::Trial::new(&render_node, width, height, scale)?;
    let effects_lab = std::env::var("LUMA_EFFECTS_LAB").as_deref() == Ok("1");
    let mut state = App {
        effects: mode,
        compositor_state: CompositorState::new::<App>(&dh),
        xdg: XdgShellState::new::<App>(&dh),
        layers: WlrLayerShellState::new::<App>(&dh),
        shm_state: ShmState::new::<App>(&dh, vec![]),
        data_device_state: DataDeviceState::new::<App>(&dh),
        seat_state,
        seat,
        dh,
        dma,
        #[cfg(not(feature = "vulkan-lab"))]
        renderer,
        current: Workspace {
            space,
            ..Default::default()
        },
        desktops: Desktops::default(),
        sender: control.try_clone()?,
        runtime: runtime.clone(),
        output,
        scale,
        popups: Default::default(),
        dirty: true,

        drag: None,
        move_button: false,
        pointer: (width as f64 / (2. * scale), height as f64 / (2. * scale)).into(),
        cursor: cursor::Cursor::new(direct, scale),
        buttons: 0,
        down: vec![],
        cycle: None,
    };
    eprintln!(
        "Luma: {width}x{height} @ {} mHz, scale={scale}, {}",
        refresh_mhz,
        render_node.display()
    );
    let epoch = Instant::now();
    let period = Duration::from_nanos(1_000_000_000_000 / refresh_mhz as u64);
    let mut next = epoch;
    #[cfg(not(feature = "vulkan-lab"))]
    let mut first = true;
    #[cfg(feature = "monitor")]
    let software = software(&mut state.renderer);
    #[cfg(not(feature = "vulkan-lab"))]
    let mut preview = preview::Preview::new(&runtime, width, height)?;
    loop {
        let (devices, ready) = ([-1; 5], true);
        #[cfg(feature = "monitor")]
        let (devices, ready) = match monitor.as_mut() {
            Some(m) => (m.fds()?, m.ready()),
            None => (devices, ready),
        };
        let mut fds = [
            listen.as_raw_fd(),
            display.as_fd().as_raw_fd(),
            control.as_raw_fd(),
            devices[0],
            devices[1],
            devices[2],
            devices[3],
            devices[4],
        ]
        .map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        let wake = if state.dirty {
            Some(next)
        } else {
            state.cursor.wake()
        };
        let ts = wake.filter(|_| ready).map(|t| {
            let left = t.saturating_duration_since(Instant::now());
            libc::timespec {
                tv_sec: left.as_secs() as _,
                tv_nsec: left.subsec_nanos() as _,
            }
        });
        // All descriptors remain valid through ppoll. No wakeups on an idle output.
        let n = unsafe {
            libc::ppoll(
                fds.as_mut_ptr(),
                fds.len() as _,
                ts.as_ref().map_or(std::ptr::null(), |t| t as *const _),
                std::ptr::null(),
            )
        };
        if n < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e.into());
        }
        state.dirty |= ready && state.cursor.due(Instant::now());
        #[cfg(feature = "monitor")]
        if let Some(m) = monitor.as_mut() {
            if !m.dispatch(&fds[3..], &mut state, epoch.elapsed().as_millis() as u32)? {
                return Ok(());
            }
        }
        while let Some(stream) = listen.accept()? {
            display
                .handle()
                .insert_client(stream, Arc::new(ClientState::default()))?;
        }
        display.dispatch_clients(&mut state)?;
        if state.desktops.grab.as_ref().is_some_and(|g| g.has_ended()) {
            state.dismiss_popups();
            state.focus(state.front());
            state.refresh_pointer();
        }
        let mut data = [0u8; 256];
        while let Ok(n) = control.recv(&mut data) {
            let msg = std::str::from_utf8(&data[..n]).unwrap_or_default();
            #[cfg(not(feature = "vulkan-lab"))]
            if let Some(name) = msg.strip_prefix("wallpaper ") {
                let ok = switchable
                    && wallpaper::replace(&mut state, &mut wallpaper, name, width, height).is_ok();
                let _ = control.send_to(if ok { b"ok" } else { b"no" }, runtime.join("wall-reply"));
                continue;
            }
            if msg == "log-out" {
                // A clean exit tells the launcher to end the session.
                return Ok(());
            }
            if msg == "status" {
                state.notify_panel(if state.effects.glass {
                    "glass-on"
                } else {
                    "glass-off"
                });
            }
            if effects_lab {
                if let Some(index) = msg
                    .strip_prefix("bench-dock ")
                    .and_then(|s| s.parse::<i32>().ok())
                {
                    if state.buttons == 0 && (0..=4).contains(&index) {
                        let (x, y) = if index == 4 {
                            (960, 540)
                        } else {
                            (
                                960 - dock_layout::width(54) / 2
                                    + dock_layout::PAD
                                    + 37
                                    + 66 * index,
                                1025,
                            )
                        };
                        state.mouse(x as u16, y, 0, epoch.elapsed().as_millis() as u32);
                    }
                    continue;
                }
                if let Some(mode) = msg.strip_prefix("effects ").and_then(mode::Mode::parse) {
                    #[cfg(not(feature = "vulkan-lab"))]
                    let ready = effects.prepare(&mut state.renderer, mode).is_ok();
                    #[cfg(feature = "vulkan-lab")]
                    let ready = true;
                    if ready {
                        state.effects = mode;
                        state.notify_panel(if mode.glass { "glass-on" } else { "glass-off" });
                        state.dirty = true;
                    }
                    continue;
                }
                if let Some((x, y)) = msg
                    .strip_prefix("bench-move ")
                    .and_then(|v| v.split_once(' '))
                {
                    if let (Ok(x), Ok(y), Some(w)) =
                        (x.parse::<i32>(), y.parse::<i32>(), state.front())
                    {
                        let size = state.extent();
                        if (0..size.w).contains(&x)
                            && (0..size.h).contains(&y)
                            && app_id(&w) == "org.luma.Notes"
                            && state.current.full.is_none()
                        {
                            state.current.space.map_element(w, (x, y), false);
                            state.dirty = true;
                        }
                    }
                    continue;
                }
            }
            if direct {
                state.control(msg);
                continue;
            }
            match msg {
                #[cfg(not(feature = "vulkan-lab"))]
                "capture" => {
                    preview.request();
                    state.dirty = true
                }
                _ => state.message(msg, epoch.elapsed().as_millis() as u32),
            }
        }
        // Leave the start screen in place until the login screen has something to show.
        if first && input::greeter() && !state.current.space.elements().any(has_picture) {
            state.dirty = false;
        }
        if ready && state.dirty && Instant::now() >= next {
            let now = Instant::now();
            next = if now > next + period {
                now + period
            } else {
                next + period
            };
            state.dirty = false;
            state.current.space.refresh();
            state.popups.cleanup();
            let mut layers = layer_map_for_output(&state.output);
            layers.cleanup();
            drop(layers);
            #[cfg(feature = "vulkan-lab")]
            if !trial.draw(&state, monitor.as_mut().unwrap())? {
                state.dirty = true;
            }
            #[cfg(not(feature = "vulkan-lab"))]
            {
                let (width, height) = (width as i32, height as i32);
                let age = if first { 0 } else { 1 };
                #[cfg(feature = "monitor")]
                let age = monitor.as_ref().map_or(age, |m| m.age());
                #[allow(unused_mut)]
                let mut extra: Vec<Draw> = Vec::new();
                state.draw_cursor(&mut extra)?;
                if let Some((win, _, _)) = &state.current.full {
                    use smithay::backend::renderer::element::AsRenderElements;
                    let space = &state.current.space;
                    for w in space.elements().rev() {
                        if w != win && !dialogs::belongs(w, win) {
                            continue;
                        }
                        let at = space.element_location(w).unwrap() - w.geometry().loc;
                        let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = w
                            .render_elements(
                                &mut state.renderer,
                                at.to_physical_precise_round(state.scale),
                                state.scale.into(),
                                1.,
                            );
                        extra.extend(elements.into_iter().map(Draw::from));
                    }
                } else {
                    let scene = space_render_elements(
                        &mut state.renderer,
                        [&state.current.space],
                        &state.output,
                        1.,
                    )?;
                    extra.extend(scene.into_iter().map(Draw::from));
                    if let Some(bg) = &wallpaper {
                        let src = Rectangle::from_size((width as f64, height as f64).into());
                        extra.push(
                            TextureRenderElement::from_texture_render_buffer(
                                (0., 0.),
                                bg,
                                None,
                                Some(src),
                                Some(state.extent()),
                                Kind::Unspecified,
                            )
                            .into(),
                        );
                    }
                    if let Err(err) = effects.decorate(&mut state, &mut extra) {
                        eprintln!("Disabling effects: {err}");
                        state.effects = mode::Mode::parse("off").unwrap();
                        state.notify_panel("glass-off");
                        state.dirty = true;
                        continue;
                    }
                }
                let mut fb = match buffer.as_mut() {
                    Some(b) => state.renderer.bind(b)?,
                    #[cfg(feature = "monitor")]
                    None => state.renderer.bind(monitor.as_mut().unwrap().back())?,
                    #[cfg(not(feature = "monitor"))]
                    None => unreachable!(),
                };
                let result = tracker.render_output(
                    &mut state.renderer,
                    &mut fb,
                    age,
                    &extra,
                    [0.14, 0.12, 0.26, 1.],
                )?;
                #[cfg(feature = "monitor")]
                let drawn = software.then(|| result.sync.clone());
                if first {
                    wallpaper::release_staging_pages();
                }
                first = false;
                if preview.needed(result.damage.is_some()) {
                    let map = state.renderer.copy_framebuffer(
                        &fb,
                        Rectangle::from_size((width, height).into()),
                        Fourcc::Abgr8888,
                    )?;
                    preview.send(state.renderer.map_texture(&map)?);
                }
                drop(fb);
                #[cfg(feature = "monitor")]
                if let Some(m) = monitor.as_mut() {
                    if let Some(drawn) = drawn {
                        let _ = drawn.wait();
                    }
                    if result.damage.is_some() && !m.present()? {
                        state.dirty = true;
                    }
                }
            }
            let time = epoch.elapsed();
            state.send_cursor_frame(time);
            for w in state.current.space.elements() {
                w.send_frame(&state.output, time, None, |_, _| Some(state.output.clone()))
            }
            for layer in layer_map_for_output(&state.output).layers() {
                layer.send_frame(&state.output, time, None, |_, _| Some(state.output.clone()))
            }
        }
        display.flush_clients()?;
    }
}

fn has_picture(w: &Window) -> bool {
    !w.bbox().is_empty()
}

/// Virtual displays copy the picture as soon as it is presented. A processor that draws in
/// the background would leave it half finished there. Graphics cards order this themselves.
#[cfg(feature = "monitor")]
fn software(renderer: &mut GlesRenderer) -> bool {
    use smithay::backend::renderer::gles::ffi;
    renderer
        .with_context(|gl| {
            // The driver owns this string for the lifetime of the context.
            let name = unsafe { gl.GetString(ffi::RENDERER) };
            !name.is_null()
                && ["llvmpipe", "softpipe"].iter().any(|n| {
                    unsafe { std::ffi::CStr::from_ptr(name.cast()) }
                        .to_string_lossy()
                        .starts_with(n)
                })
        })
        .unwrap_or(false)
}
