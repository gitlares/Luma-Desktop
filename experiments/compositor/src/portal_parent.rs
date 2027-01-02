//! Export Wayland parent handles for desktop portal clients. Only the panel
//! consumes these references. Never infer an owner from keyboard focus.
use super::*;
use smithay::reexports::{
    wayland_protocols::xdg::foreign::{
        zv1::server::{
            zxdg_exported_v1::ZxdgExportedV1,
            zxdg_exporter_v1::{self, ZxdgExporterV1},
        },
        zv2::server::{
            zxdg_exported_v2::ZxdgExportedV2,
            zxdg_exporter_v2::{self, ZxdgExporterV2},
        },
    },
    wayland_server::{DataInit, Dispatch, GlobalDispatch, New},
};

pub(super) fn register(dh: &DisplayHandle) {
    dh.create_global::<App, ZxdgExporterV1, _>(1, ());
    dh.create_global::<App, ZxdgExporterV2, _>(1, ());
}

macro_rules! exporter {
    ($factory:ident,$object:ident,$protocol:ident,$method:ident) => {
        impl GlobalDispatch<$factory, ()> for App {
            fn bind(
                _: &mut Self,
                _: &DisplayHandle,
                _: &Client,
                id: New<$factory>,
                _: &(),
                init: &mut DataInit<'_, Self>,
            ) {
                init.init(id, ());
            }
        }
        impl Dispatch<$factory, ()> for App {
            fn request(
                state: &mut Self,
                _: &Client,
                _: &$factory,
                request: $protocol::Request,
                _: &(),
                _: &DisplayHandle,
                init: &mut DataInit<'_, Self>,
            ) {
                if let $protocol::Request::$method { id, surface } = request {
                    let token = std::fs::read_to_string("/proc/sys/kernel/random/uuid")
                        .unwrap_or_default()
                        .trim()
                        .to_owned();
                    let export = init.init(id, token.clone());
                    if !token.is_empty()
                        && with_states(&surface, |s| {
                            s.data_map.get::<XdgToplevelSurfaceData>().is_some()
                        })
                    {
                        state.exports.insert(token.clone(), surface);
                    }
                    export.handle(token);
                }
            }
        }
        impl Dispatch<$object, String> for App {
            fn request(
                _: &mut Self,
                _: &Client,
                _: &$object,
                _: <$object as Resource>::Request,
                _: &String,
                _: &DisplayHandle,
                _: &mut DataInit<'_, Self>,
            ) {
            }
            fn destroyed(state: &mut Self, _: ClientId, _: &$object, token: &String) {
                state.exports.remove(token);
            }
        }
    };
}
exporter!(ZxdgExporterV1, ZxdgExportedV1, zxdg_exporter_v1, Export);
exporter!(
    ZxdgExporterV2,
    ZxdgExportedV2,
    zxdg_exporter_v2,
    ExportToplevel
);
impl App {
    pub(super) fn link_portal(&mut self, s: &ToplevelSurface, token: &str) {
        let child = s.wl_surface();
        // Remove transport metadata before publishing the application identity.
        with_states(child, |st| {
            if let Some(data) = st.data_map.get::<XdgToplevelSurfaceData>() {
                data.lock().unwrap().app_id = Some("org.luma.PDF".into());
            }
        });
        let Some(parent) = self.exports.get(token).filter(|p| p.is_alive()).cloned() else {
            return;
        };
        if !layer_map_for_output(&self.output).layers().any(|l| {
            l.namespace() == "luma-panel" && l.wl_surface().id().same_client_as(&child.id())
        }) || !smithay::wayland::shell::is_valid_parent(child, &parent)
        {
            return;
        }
        with_states(child, |st| {
            if let Some(data) = st.data_map.get::<XdgToplevelSurfaceData>() {
                let mut data = data.lock().unwrap();
                data.parent = Some(parent);
                data.modal = true;
            }
        });
        self.adopt(s);
    }
}
