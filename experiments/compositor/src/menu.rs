//! Menu addresses of client windows, relayed to the panel. The compositor never
//! calls D-Bus, and the panel reads the menu outside the input path.
use super::{App, app_id, top};
use smithay::wayland::compositor::with_states;
use std::sync::Mutex;
use wayland_protocols_plasma::appmenu::server::{
    org_kde_kwin_appmenu::{self as kde, OrgKdeKwinAppmenu as KdeMenu},
    org_kde_kwin_appmenu_manager::{self as manager, OrgKdeKwinAppmenuManager as KdeManager},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, Weak,
    backend::{ClientId, ObjectId},
    protocol::wl_surface::WlSurface,
};

mod gtk {
    use wayland_server;
    use wayland_server::protocol::*;
    pub mod __interfaces {
        use wayland_server::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("src/gtk-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_server_code!("src/gtk-v1.xml");
}
use gtk::{
    gtk_shell1::{self as shell, GtkShell1},
    gtk_surface1::{self as surface, GtkSurface1},
};

/// The panel only reads menus on Luma's private bus. Elsewhere clients keep theirs.
pub fn register(dh: &DisplayHandle) {
    if std::env::var("LUMA_PRIVATE_BUS").as_deref() != Ok("1") {
        return;
    }
    dh.create_global::<App, GtkShell1, _>(1, ());
    dh.create_global::<App, KdeManager, _>(2, ());
}

#[derive(Default)]
struct Exports {
    gtk: Option<Export>,
    kde: Option<Export>,
}

struct Export {
    owner: ObjectId,
    bus: String,
    menu: Option<String>,
    bar: Option<String>,
    app_actions: Option<String>,
    window_actions: Option<String>,
}

fn path(value: Option<String>) -> Option<String> {
    value.filter(|v| {
        v.len() <= 1024
            && (v == "/"
                || v.strip_prefix('/').is_some_and(|p| {
                    p.split('/').all(|part| {
                        !part.is_empty()
                            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    })
                }))
    })
}

fn address(bus: &str, unique: bool) -> bool {
    let name = bus.strip_prefix(':');
    if unique && name.is_none() {
        return false;
    }
    let bare = name.unwrap_or(bus);
    bus.len() <= 255
        && bare.contains('.')
        && bare.split('.').all(|p| {
            !p.is_empty()
                && (name.is_some() || !p.as_bytes()[0].is_ascii_digit())
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
}

fn update(surface: &Weak<WlSurface>, owner: ObjectId, gtk: bool, next: Option<Export>) {
    let Ok(s) = surface.upgrade() else { return };
    with_states(&s, |data| {
        let exports = data
            .data_map
            .get_or_insert_threadsafe(|| Mutex::new(Exports::default()));
        let mut exports = exports.lock().unwrap();
        let slot = if gtk {
            &mut exports.gtk
        } else {
            &mut exports.kde
        };
        if next.is_none() && !slot.as_ref().is_some_and(|e| e.owner == owner) {
            return;
        }
        *slot = next;
    });
}

/// The panel's description of a window's menu. Addresses hold no spaces.
fn describe(surface: &WlSurface) -> Option<String> {
    with_states(surface, |data| {
        let exports = data.data_map.get::<Mutex<Exports>>()?.lock().unwrap();
        if let Some((e, menu)) = exports.kde.as_ref().and_then(|e| Some((e, e.menu.as_ref()?))) {
            return Some(format!("kde {} {menu}", e.bus));
        }
        let e = exports.gtk.as_ref()?;
        let or = |p: &Option<String>| p.clone().unwrap_or_else(|| "-".into());
        Some(format!(
            "gtk {} {} {} {}",
            e.bus,
            e.bar.as_ref()?,
            or(&e.app_actions),
            or(&e.window_actions)
        ))
    })
}

impl App {
    /// A dialog without a menu keeps the one of its application.
    pub(super) fn publish_menu(&self) {
        let line = self.front().and_then(|front| {
            describe(top(&front).wl_surface()).or_else(|| {
                let id = app_id(&front);
                self.current
                    .space
                    .elements()
                    .rev()
                    .filter(|w| app_id(w) == id)
                    .find_map(|w| describe(top(w).wl_surface()))
            })
        });
        self.notify_panel(&format!("menu {}", line.as_deref().unwrap_or("none")));
    }
}

impl GlobalDispatch<GtkShell1, ()> for App {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<GtkShell1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        // GTK_SHELL1_CAPABILITY_GLOBAL_MENU_BAR: GTK hides its own menubar.
        init.init(new, ()).capabilities(2);
    }
}

impl Dispatch<GtkShell1, ()> for App {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &GtkShell1,
        request: shell::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let shell::Request::GetGtkSurface { id, surface } = request {
            init.init(id, surface.downgrade());
        }
    }
}

impl Dispatch<GtkSurface1, Weak<WlSurface>> for App {
    fn request(
        state: &mut Self,
        _: &Client,
        obj: &GtkSurface1,
        request: surface::Request,
        s: &Weak<WlSurface>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let surface::Request::SetDbusProperties {
            bus,
            app_menu,
            bar,
            window,
            actions,
            ..
        } = request
        {
            let next = bus.filter(|b| address(b, true)).map(|bus| Export {
                owner: obj.id(),
                bus,
                menu: path(app_menu),
                bar: path(bar),
                app_actions: path(actions),
                window_actions: path(window),
            });
            update(s, obj.id(), true, next);
            state.publish_menu();
        }
    }
    fn destroyed(state: &mut Self, _: ClientId, obj: &GtkSurface1, s: &Weak<WlSurface>) {
        update(s, obj.id(), true, None);
        state.publish_menu();
    }
}

impl GlobalDispatch<KdeManager, ()> for App {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        new: New<KdeManager>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(new, ());
    }
}

impl Dispatch<KdeManager, ()> for App {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &KdeManager,
        request: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let manager::Request::Create { id, surface } = request {
            init.init(id, surface.downgrade());
        }
    }
}

impl Dispatch<KdeMenu, Weak<WlSurface>> for App {
    fn request(
        state: &mut Self,
        _: &Client,
        obj: &KdeMenu,
        request: kde::Request,
        s: &Weak<WlSurface>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let kde::Request::SetAddress {
            service_name: bus,
            object_path,
        } = request
        {
            let next = path(Some(object_path))
                .filter(|_| address(&bus, false))
                .map(|p| Export {
                    owner: obj.id(),
                    bus,
                    menu: Some(p),
                    bar: None,
                    app_actions: None,
                    window_actions: None,
                });
            update(s, obj.id(), false, next);
            state.publish_menu();
        }
    }
    fn destroyed(state: &mut Self, _: ClientId, obj: &KdeMenu, s: &Weak<WlSurface>) {
        update(s, obj.id(), false, None);
        state.publish_menu();
    }
}

#[test]
fn reject_malformed_addresses() {
    assert!(address(":1.234", true));
    assert!(address("org.example.Menu", false));
    assert!(!address("org.example.Menu", true));
    for name in ["", ":1", "org./a", "org..Menu", "org.3bad"] {
        assert!(!address(name, false));
    }
    for p in ["/", "/a/b_1"] {
        assert!(path(Some(p.into())).is_some());
    }
    for p in ["", "a", "/a/", "/a//b", "/bad.name"] {
        assert!(path(Some(p.into())).is_none());
    }
}
