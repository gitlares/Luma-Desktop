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
mod canvas;
mod clipboard;
mod cursor;
mod delegates;
#[path = "../../desktop_entries.rs"]
mod desktop_entries;
mod devices;
mod dialogs;
#[cfg(not(feature = "vulkan-lab"))]
mod flow;
mod gestures;
mod input;
mod lock;
#[path = "../../lock_rules.rs"]
mod lock_rules;
mod media;
#[cfg(feature = "menu-lab")]
mod menu;
mod portal_parent;
mod resize;
mod saver;
#[path = "../../saver_rules.rs"]
mod saver_rules;
mod workspaces;
use workspaces::{Desktops, Workspace};
mod display;
#[path = "../../dock_layout.rs"]
mod dock_layout;
#[cfg(not(feature = "vulkan-lab"))]
mod effects;
mod heads;
#[cfg(feature = "monitor")]
mod hotplug;
mod idle;
mod mode;
#[cfg(feature = "monitor")]
mod monitor;
mod outputs;
#[cfg(not(feature = "vulkan-lab"))]
#[path = "../../people.rs"]
#[allow(dead_code)]
mod people;
#[cfg(not(feature = "vulkan-lab"))]
mod preview;
#[cfg(feature = "monitor")]
mod remote;
#[path = "../../sessions.rs"]
mod sessions;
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
use outputs::Screen;
type Pt = Point<i32, Logical>;
type Result<T, E = Box<dyn std::error::Error>> = std::result::Result<T, E>;
struct App {
    lock: Option<lock::Lock>,
    idle: idle::Idle,
    saver: saver::Saver,
    /// A console to show next, where another person has a session.
    leave: Option<i32>,
    dh: DisplayHandle,
    compositor_state: CompositorState,
    xdg: XdgShellState,
    exports: std::collections::HashMap<String,WlSurface>,
    shm_state: ShmState,
    seat_state: SeatState<Self>,
    data_device_state: DataDeviceState,
    clipboard: clipboard::Clipboard,
    seat: Seat<Self>,
    layers: WlrLayerShellState,
    dma: DmabufState,
    effects: mode::Mode,
    #[cfg(not(feature = "vulkan-lab"))]
    renderer: GlesRenderer,
    /// The main display, which holds the menu bar and the Dock.
    output: Output,
    scale: f64,
    /// Connector name of the main display.
    main: String,
    /// The displays that extend the main one.
    heads: Vec<heads::Head>,
    leaving: Vec<smithay::reexports::wayland_server::backend::GlobalId>,
    current: Workspace,
    desktops: Desktops,
    runtime: PathBuf,
    sender: UnixDatagram,
    popups: PopupManager,
    dirty: bool,
    pointer: Point<f64, Logical>,
    cursor: cursor::Cursor,
    resize: Option<resize::Resize>,
    resize_edge: u32,
    drag: Option<(Window, Pt)>,
    move_button: bool,
    buttons: u8,
    down: Vec<u32>,
    media: media::Keys,
    cycle: Option<input::Cycle<Window>>,
    pointing: devices::Pointing,
    slide: gestures::Slide,
    /// Gestures that an application is receiving.
    swiping: bool,
    pinching: bool,
    holding: bool,
    /// Fractions of wheel steps left over by the scrolling speed.
    wheel_rest: (f64, f64),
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
        if self.lock.is_some() {
            return;
        }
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
            // A window on another display does not end full screen.
            let over = |w: &Window| {
                *w == full || dialogs::belongs(w, &full) || self.room(w) != self.room(&full)
            };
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
            let visibility_changed = refresh_shown(&w);
            if shown(&w) {
                self.resize_commit(&w);
            } else if self.resize.as_ref().is_some_and(|r| r.window == w) {
                self.resize = None;
                self.resize_edge = 0;
            }
            if visibility_changed {
                if shown(&w) {
                    let rooms = self.rects();
                    self.current.place(&w, &rooms);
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
            .and_then(|w| Some((self.current.space.element_location(&w)?, self.room(&w))))
            .map(|(pos, room)| (pos + get_popup_toplevel_coords(&popup), room));
        let geometry = match origin {
            Some((pos, room)) => {
                p.get_unconstrained_geometry(Rectangle::new(room.loc - pos, room.size))
            }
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
        self.cancel_resize();
        if on && self.current.full.is_none() {
            let Some(loc) = self.current.space.element_location(&w) else {
                return;
            };
            self.current.full = Some((w.clone(), loc, w.geometry().size));
            let room = self.room(&w);
            top(&w).with_pending_state(|s| {
                s.size = Some(room.size);
                s.states.set(xdg_toplevel::State::Fullscreen);
            });
            self.current.space.map_element(w.clone(), room.loc, true);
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
        if let Some(text) = verb.strip_prefix("input ") {
            self.pointing.command(text);
            return;
        }
        if let Some(app) = verb.strip_prefix("drop ") {
            self.drop_application(app);
            return;
        }
        if verb == "lock" && !input::greeter() {
            self.lock_screen(0);
            return;
        }
        if matches!(verb, "preferences" | "saver-rules") {
            self.saver.reload();
            if verb == "saver-rules" {
                return;
            }
        }
        if verb == "saver-preview" && self.lock.is_none() && !self.idle.dark() && !input::greeter()
        {
            self.saver.preview();
            return;
        }
        if verb == "lock-rules" {
            self.reload_rules();
            return;
        }
        if let Some(n) = verb.strip_prefix("console ").and_then(|n| n.parse().ok()) {
            if (1..=12).contains(&n) {
                // Nobody has logged in on the login screen.
                if !input::greeter() {
                    self.lock_screen(0);
                }
                self.leave = Some(n);
            }
            return;
        }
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
            let mut identity = app_id(&w);
            if let Some(token) = identity.strip_prefix("org.luma.PDF.") {
                self.link_portal(&s, token);
                if self.find(s.wl_surface()).is_none() {
                    return;
                }
                identity = app_id(&w);
            }
            let pos = match identity.as_str() {
                "org.luma.Notes" => (
                    ((size.w - 844) / 2).max(0),
                    ((size.h - 556) / 2).max(surfaces::BAR),
                ),
                "org.luma.Settings" => (
                    ((size.w - surfaces::WIDTH) / 2).max(0),
                    ((size.h - surfaces::settings_height(size.h)) / 2).max(surfaces::BAR),
                ),
                "org.luma.Applications" => (
                    ((size.w - surfaces::APP_WIDTH) / 2).max(0),
                    ((size.h - surfaces::app_height(size.h)) / 2).max(surfaces::BAR),
                ),
                "org.luma.Finder" | "org.luma.Trazo" | "org.luma.Terminal" => {
                    let (width, height) = match identity.as_str() {
                        "org.luma.Finder" => (842, 528),
                        "org.luma.Terminal" => (744, 532),
                        _ => (740, 510),
                    };
                    // Keep earlier title bars reachable, including after closing a middle window.
                    let max_x = (size.w - width).max(0);
                    let max_y = (size.h - height).max(surfaces::BAR);
                    let origin = if identity == "org.luma.Finder" {
                        (max_x / 2, (max_y / 2).max(surfaces::BAR))
                    } else {
                        (42.min(max_x), 70.min(max_y))
                    };
                    (0..12)
                        .map(|step| {
                            (
                                (origin.0 + 28 * step).min(max_x),
                                (origin.1 + 28 * step).min(max_y),
                            )
                        })
                        .find(|&point| {
                            !self.current.space.elements().any(|other| {
                                *other != w
                                    && self.current.space.element_location(other)
                                        == Some(point.into())
                                    && app_id(other) == identity
                            })
                        })
                        .unwrap_or(origin)
                }
                "org.luma.PDF" => {
                    let (width, height) = surfaces::print_size(size.w, size.h);
                    (((size.w - width) / 2).max(0), ((size.h - height) * 2 / 5).max(surfaces::BAR))
                }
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
            if app_id(&w) == "org.luma.Settings" && !shown(&w) {
                let height = surfaces::settings_height(size.h).min(size.h - surfaces::BAR);
                top(&w).with_pending_state(|s| s.size = Some((surfaces::WIDTH, height).into()));
            }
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
        self.exports.retain(|_,window|window!=surface.wl_surface());
        self.forget_inactive(&surface);
        if self
            .resize
            .as_ref()
            .is_some_and(|r| top(&r.window) == &surface)
        {
            self.resize = None;
            self.resize_edge = 0;
        }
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
        if let Some((w, start)) = self.drag_start(&s, &seat, serial) {
            self.begin_move(w, start);
        }
    }
    fn resize_request(
        &mut self,
        s: ToplevelSurface,
        seat: wl_seat::WlSeat,
        serial: Serial,
        edge: xdg_toplevel::ResizeEdge,
    ) {
        if let Some((w, start)) = self.drag_start(&s, &seat, serial) {
            self.begin_resize(w, start, edge as u32);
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
        if self.lock.is_some()
            || !self.seat.owns(&seat)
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
        let scale = self.scale_for(&s);
        with_states(&s, |st| {
            with_fractional_scale(st, |f| f.set_preferred_scale(scale))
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
    if std::env::args().nth(1).as_deref() == Some("--lock-auth") {
        lock::authenticate();
    }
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
    let _gestures = smithay::wayland::pointer_gestures::PointerGesturesState::new::<App>(&dh);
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

    let mut lab = outputs::Virtual::new(display::dimensions(
        &std::env::var("LUMA_MODE")
            .ok()
            .filter(|s| s != "auto")
            .unwrap_or_else(|| "1280x800".into()),
    )?)?;
    #[cfg(feature = "monitor")]
    let looks = monitor.as_ref().map_or(lab.looks(), |m| m.looks());
    #[cfg(not(feature = "monitor"))]
    let looks = lab.looks();
    // The others join once the loop runs.
    let look = looks.into_iter().next().ok_or("No display")?;
    let outputs::Look { mode, scale, .. } = look;
    let mm = if direct { look.mm } else { (340, 212) };
    let (width, height) = (mode.size.w, mode.size.h);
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
    let mut papers = wallpaper::Papers::default();
    #[cfg(not(feature = "vulkan-lab"))]
    if let Some(path) = std::env::var_os("LUMA_BACKGROUND_RGBA") {
        let size = wallpaper::prepared_size((width, height));
        papers.load(&mut renderer, &PathBuf::from(path), size)?;
    }
    #[cfg(not(feature = "vulkan-lab"))]
    let switchable = std::env::var_os("LUMA_WALLPAPER_TOOL").is_some() && !papers.is_empty();
    #[cfg(not(feature = "vulkan-lab"))]
    if switchable {
        // The launcher owns this temporary staging copy in the private runtime directory.
        let _ = std::fs::remove_file(runtime.join("wall.rgba"));
    }
    #[allow(unused_mut)]
    let mut mode =
        mode::Mode::parse(&std::env::var("LUMA_EFFECTS").unwrap_or_else(|_| "both".into()))
            .ok_or("Unknown effects mode")?;
    #[cfg(not(feature = "vulkan-lab"))]
    if let Err(e) = effects::Effects::default().prepare(&mut renderer, mode) {
        eprintln!("Disabling effects: {e}");
        mode = mode::Mode::parse("off").unwrap();
    }
    #[cfg(feature = "vulkan-lab")]
    let mut trial = vulkan::Trial::new(&render_node, width, height, scale)?;
    let effects_lab = std::env::var("LUMA_EFFECTS_LAB").as_deref() == Ok("1");
    smithay::wayland::idle_inhibit::IdleInhibitManagerState::new::<App>(&dh);
    portal_parent::register(&dh);
    let mut state = App {
        exports: Default::default(),
        lock: None,
        idle: idle::Idle::new(direct),
        saver: saver::Saver::new(),
        leave: None,
        effects: mode,
        compositor_state: CompositorState::new::<App>(&dh),
        xdg: XdgShellState::new::<App>(&dh),
        layers: WlrLayerShellState::new::<App>(&dh),
        shm_state: ShmState::new::<App>(&dh, vec![]),
        data_device_state: DataDeviceState::new::<App>(&dh),
        clipboard: clipboard::Clipboard::new(),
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
        main: look.name.clone(),
        heads: vec![],
        leaving: vec![],
        popups: Default::default(),
        dirty: true,

        resize: None,
        resize_edge: 0,
        drag: None,
        move_button: false,
        pointer: (width as f64 / (2. * scale), height as f64 / (2. * scale)).into(),
        cursor: cursor::Cursor::new(direct, scale),
        buttons: 0,
        down: vec![],
        media: media::Keys::default(),
        cycle: None,
        pointing: devices::Pointing::load(),
        slide: Default::default(),
        swiping: false,
        pinching: false,
        holding: false,
        wheel_rest: (0., 0.),
    };
    eprintln!(
        "Luma: {width}x{height} @ {} mHz, scale={scale}, {}",
        refresh_mhz,
        render_node.display()
    );
    if std::env::var_os("LUMA_RECOVERY").is_some() {
        #[cfg(feature = "vulkan-lab")]
        return Err("Recovery requires the production renderer".into());
        #[cfg(not(feature = "vulkan-lab"))]
        state.lock_screen(0);
    }
    let epoch = Instant::now();
    #[cfg(feature = "vulkan-lab")]
    let mut canvases = vec![canvas::Canvas::new(look)?];
    #[cfg(not(feature = "vulkan-lab"))]
    let mut canvases = vec![canvas::Canvas::new(&mut state, look, direct)?];
    #[cfg(not(feature = "vulkan-lab"))]
    let mut preview = preview::Preview::new(&runtime, width, height)?;
    // The display a viewer sees.
    #[cfg(not(feature = "vulkan-lab"))]
    let mut watched = 0;
    let mut hold = input::greeter();
    let mut choices = outputs::Choices::new(runtime.clone());
    // Settings renders wallpapers at this size.
    std::fs::write(runtime.join("output-size"), format!("{width}x{height}"))?;
    #[cfg(not(feature = "vulkan-lab"))]
    papers.prepare(&state, &[(width, height)]);
    loop {
        let devices = [-1; 5];
        #[cfg(feature = "monitor")]
        let devices = match monitor.as_mut() {
            Some(m) => m.fds()?,
            None => devices,
        };
        #[cfg(feature = "monitor")]
        let ready = |i: usize| monitor.as_ref().is_none_or(|m| m.ready(i));
        #[cfg(not(feature = "monitor"))]
        let ready = |_: usize| true;
        let mut fds = [
            listen.as_raw_fd(),
            display.as_fd().as_raw_fd(),
            control.as_raw_fd(),
            devices[0],
            devices[1],
            devices[2],
            if state.lock.is_some() { -1 } else { devices[3] },
            devices[4],
            state.clipboard.read_fd(),
            state.clipboard.write_fd(),
            state.lock.as_ref().map_or(-1, lock::Lock::fd),
        ]
        .map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        fds[9].events = libc::POLLOUT;
        let drawing = canvases.iter().enumerate();
        let drawing = drawing.filter(|(i, c)| (c.stale || state.dirty) && ready(*i));
        let any = (0..canvases.len()).any(&ready);
        let wake = drawing
            .map(|(_, c)| c.next)
            .chain(state.cursor.wake().filter(|_| any && state.lock.is_none()))
            .chain(state.lock.as_ref().and_then(lock::Lock::wake))
            .chain(state.idle.wake())
            .chain(state.saver.wake())
            .chain(choices.wake())
            .chain(state.media.wake())
            .chain(state.clipboard.deadline())
            .min();
        let ts = wake.map(|t| {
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
        state.dirty |= any && state.cursor.due(Instant::now());
        #[cfg(feature = "monitor")]
        if let Some(m) = monitor.as_mut() {
            m.dispatch(&fds[3..8], &mut state, epoch.elapsed().as_millis() as u32)?;
        }
        if let Some(message) = state.media.tick(Instant::now()) {
            state.notify_panel(message);
        }
        while let Some(stream) = listen.accept()? {
            display
                .handle()
                .insert_client(stream, Arc::new(ClientState::default()))?;
        }
        display.dispatch_clients(&mut state)?;
        state.clipboard.dispatch(&state.dh, &state.seat);
        if state.desktops.grab.as_ref().is_some_and(|g| g.has_ended()) {
            state.dismiss_popups();
            state.focus(state.front());
            state.refresh_pointer();
        }
        let mut data = [0u8; 1024];
        for _ in 0..128 {
            let Ok(n) = control.recv(&mut data) else {
                break;
            };
            let msg = std::str::from_utf8(&data[..n]).unwrap_or_default();
            if state.lock.is_some()
                && !msg.starts_with("console ")
                && (direct
                    || !(msg.starts_with("key ") || matches!(msg, "capture" | "view 0" | "view 1")))
            {
                continue;
            }
            #[cfg(not(feature = "vulkan-lab"))]
            if let Some(name) = msg.strip_prefix("wallpaper ") {
                let ok = switchable && papers.replace(&mut state, name, canvases[0].size());
                let _ = control.send_to(if ok { b"ok" } else { b"no" }, runtime.join("wall-reply"));
                continue;
            }
            #[cfg(not(feature = "vulkan-lab"))]
            if let Some(text) = msg.strip_prefix("wallpaper-sized ") {
                papers.sized(&mut state, text);
                continue;
            }
            if let Some(text) = msg.strip_prefix("display ") {
                if !direct && outputs::cable(text, &mut lab) {
                    continue;
                }
                #[cfg(feature = "monitor")]
                if let Some(m) = monitor.as_mut() {
                    choices.command(text, m, &state);
                    continue;
                }
                choices.command(text, &mut lab, &state);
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
                        state.mouse_at(x as u16, y, 0, epoch.elapsed().as_millis() as u32);
                    }
                    continue;
                }
                if let Some(mode) = msg.strip_prefix("effects ").and_then(mode::Mode::parse) {
                    #[cfg(not(feature = "vulkan-lab"))]
                    let ready = canvases
                        .iter_mut()
                        .all(|c| c.prepare(&mut state, mode).is_ok());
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
                #[cfg(not(feature = "vulkan-lab"))]
                "view 0" | "view 1" => {
                    watched = usize::from(msg == "view 1").min(canvases.len() - 1);
                    let (w, h) = canvases[watched].size();
                    preview.resize(w, h);
                }
                _ => state.message(msg, epoch.elapsed().as_millis() as u32),
            }
        }
        #[cfg(feature = "monitor")]
        let screen: &mut dyn Screen = match monitor.as_mut() {
            Some(m) => m,
            None => &mut lab,
        };
        #[cfg(not(feature = "monitor"))]
        let screen: &mut dyn Screen = &mut lab;
        choices.follow(screen, &state);
        let looks = screen.looks();
        // Without any display the desktop waits as it was.
        if !looks.is_empty() && !looks.iter().eq(canvases.iter().map(|c| &c.look)) {
            #[cfg(feature = "vulkan-lab")]
            return Err("The Vulkan lab keeps its first display setup".into());
            #[cfg(not(feature = "vulkan-lab"))]
            {
                for l in &looks {
                    let (w, h) = (l.mode.size.w, l.mode.size.h);
                    eprintln!(
                        "Display {} {}: {w}x{h} @ {} mHz, scale={}",
                        l.name, l.role, l.mode.refresh, l.scale
                    );
                }
                let main = looks[0].mode.size;
                std::fs::write(
                    runtime.join("output-size"),
                    format!("{}x{}", main.w, main.h),
                )?;
                state.arrange(&looks);
                canvas::follow(&mut canvases, &looks, &mut state, direct)?;
                watched = watched.min(canvases.len() - 1);
                let (w, h) = canvases[watched].size();
                preview.resize(w, h);
                let used: Vec<_> = canvases
                    .iter()
                    .filter(|c| c.look.role != outputs::Role::Mirror)
                    .map(|c| c.size())
                    .collect();
                papers.prepare(&state, &used);
            }
        }
        state.dirty |= state.animate();
        if std::mem::take(&mut state.pointing.changed) {
            #[cfg(feature = "monitor")]
            if let Some(m) = monitor.as_mut() {
                m.configure_input(&mut state.pointing);
            }
            if let Err(e) = state.pointing.publish(&state.runtime) {
                eprintln!("Input list not written: {e}");
            }
            let _ = state
                .sender
                .send_to(b"input", state.runtime.join("luma-settings"));
        }
        // Leave the start screen in place until the login screen has something to show.
        if hold && state.lock.is_none() {
            hold = !state.current.space.elements().any(has_picture);
            state.dirty = !hold;
            canvases.iter_mut().for_each(|c| c.stale = false);
        }
        state.check_lock();
        #[cfg(feature = "monitor")]
        if let Some(m) = monitor.as_mut() {
            if let Some(n) = state.leave.take() {
                m.show_console(n);
            }
            state.check_idle(m.away());
            m.rest(state.idle.dark())?;
        }
        #[cfg(feature = "monitor")]
        let away = monitor.as_ref().is_some_and(|m| m.away());
        #[cfg(not(feature = "monitor"))]
        let away = false;
        #[cfg(not(feature = "vulkan-lab"))]
        let unavailable = papers.is_empty();
        #[cfg(feature = "vulkan-lab")]
        let unavailable = true;
        state.check_saver(away || unavailable);
        if std::mem::take(&mut state.dirty) {
            canvases.iter_mut().for_each(|c| c.stale = true);
        }
        #[cfg(feature = "monitor")]
        let ready = |m: &Option<monitor::Monitor>, i| m.as_ref().is_none_or(|m| m.ready(i));
        #[cfg(not(feature = "monitor"))]
        let ready = |_: &(), _: usize| true;
        #[cfg(feature = "vulkan-lab")]
        if canvases[0].due() && ready(&monitor, 0) {
            canvases[0].begin();
            state.current.space.refresh();
            state.popups.cleanup();
            layer_map_for_output(&state.output).cleanup();
            if !trial.draw(&state, monitor.as_mut().unwrap())? {
                state.dirty = true;
            }
            state.frames_done(0, epoch.elapsed());
        }
        #[cfg(not(feature = "vulkan-lab"))]
        if (0..canvases.len()).any(|i| canvases[i].due() && ready(&monitor, i)) {
            state.current.space.refresh();
            state.popups.cleanup();
            layer_map_for_output(&state.output).cleanup();
            state.send_scales();
            let views = state.views();
            for i in 0..canvases.len() {
                if !canvases[i].due() || !ready(&monitor, i) {
                    continue;
                }
                let (before, rest) = canvases.split_at_mut(i);
                let canvas = &mut rest[0];
                canvas.begin();
                let mirror = canvas.look.role == outputs::Role::Mirror;
                #[cfg(feature = "monitor")]
                let front = monitor.as_ref().and_then(|m| m.front(0));
                #[cfg(not(feature = "monitor"))]
                let front: Option<Dmabuf> = None;
                #[cfg(feature = "monitor")]
                let scanout = monitor.as_mut().map(|m| {
                    let age = m.age(i);
                    (m.back(i), age)
                });
                #[cfg(not(feature = "monitor"))]
                let scanout: Option<(&mut Dmabuf, usize)> = None;
                let changed = if state.lock.is_some() {
                    let view = views.iter().find(|v| v.name == canvas.look.name);
                    canvas.draw(&mut state, view, &papers, scanout)?
                } else if mirror {
                    let main = &mut before[0];
                    let size = main.size();
                    let renderer = &mut state.renderer;
                    match (front, main.buffer()) {
                        (Some(mut b), _) => canvas.repeat(renderer, &mut b, size, scanout)?,
                        (None, Some(b)) => canvas.repeat(renderer, b, size, scanout)?,
                        // The main display has not shown anything yet.
                        (None, None) => {
                            canvas.stale = true;
                            continue;
                        }
                    }
                    true
                } else {
                    let name = &canvas.look.name;
                    let view = views.iter().find(|v| v.name == *name).unwrap();
                    canvas.draw(&mut state, Some(view), &papers, scanout)?
                };
                if (!direct || state.lock.is_none())
                    && i == watched
                    && preview.needed(changed)
                    && let Some(b) = canvases[i].buffer()
                {
                    let size = b.size();
                    let fb = state.renderer.bind(b)?;
                    let area = Rectangle::from_size((size.w, size.h).into());
                    let map = state
                        .renderer
                        .copy_framebuffer(&fb, area, Fourcc::Abgr8888)?;
                    preview.send(state.renderer.map_texture(&map)?);
                }
                if i == 0 && changed {
                    let mirrors = canvases[1..].iter_mut();
                    mirrors
                        .filter(|c| c.look.role == outputs::Role::Mirror)
                        .for_each(|c| c.stale = true);
                }
                #[cfg(feature = "monitor")]
                if let Some(m) = monitor.as_mut()
                    && changed
                    && !m.present(i)?
                {
                    // The displays may have changed. Look at them again first.
                    state.dirty = true;
                    break;
                }
                if !mirror && state.lock.is_none() {
                    let view = views.iter().position(|v| v.name == canvases[i].look.name);
                    state.frames_done(view.unwrap(), epoch.elapsed());
                }
            }
        }
        display.flush_clients()?;
        // Keep drawing at the pace of the displays while a desktop settles.
        state.dirty |= state.lock.is_none() && state.slide.moving();
    }
}

fn has_picture(w: &Window) -> bool {
    !w.bbox().is_empty()
}
