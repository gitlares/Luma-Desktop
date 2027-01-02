//! Magnolia-only ablation. Same scene, linear imports, shader and waits for both APIs.
use super::*;
use ash::vk;
use smithay::backend::{
    allocator::{Buffer, Format, Modifier, dmabuf::WeakDmabuf, format::FormatSet},
    renderer::utils::{CommitCounter, with_renderer_surface_state},
};
use std::{collections::HashMap, os::unix::fs::MetadataExt};
mod memory;
use memory::Allocation;
#[cfg(not(feature = "wgpu-lab"))]
#[path = "vulkan/raw.rs"]
mod api;
#[cfg(feature = "wgpu-lab")]
#[path = "vulkan/managed.rs"]
mod api;

pub fn nodes(direct: bool, path: Option<PathBuf>) -> Result<(PathBuf, Result<PathBuf>)> {
    if !direct || std::env::var("LUMA_VULKAN_LAB").as_deref() != Ok("1") {
        return Err("Vulkan experiment requires the isolated physical lab".into());
    }
    let render = path.unwrap_or_else(|| "/dev/dri/renderD128".into());
    let name = render.file_name().ok_or("missing DRM node")?;
    let drm = PathBuf::from("/sys/class/drm")
        .join(name)
        .join("device/drm");
    let card = std::fs::read_dir(drm)?
        .flatten()
        .map(|e| e.file_name())
        .find(|name| name.as_encoded_bytes().starts_with(b"card"))
        .ok_or("missing DRM card")?;
    Ok((render, Ok(PathBuf::from("/dev/dri").join(card))))
}
const FORMATS: [Fourcc; 4] = [
    Fourcc::Argb8888,
    Fourcc::Abgr8888,
    Fourcc::Xrgb8888,
    Fourcc::Xbgr8888,
];

pub fn formats() -> FormatSet {
    FORMATS
        .into_iter()
        .map(|code| Format {
            code,
            modifier: Modifier::Linear,
        })
        .collect()
}
pub fn supported(buf: &Dmabuf) -> bool {
    buf.num_planes() == 1
        && !buf.y_inverted()
        && buf.offsets().next() == Some(0)
        && buf.width() > 0
        && buf.height() > 0
        && buf.height() <= 2160
        && buf.width() <= 3840
        && buf
            .strides()
            .next()
            .is_some_and(|n| n % 4 == 0 && n >= 4 * buf.width() && n <= 65536)
        && buf.format().modifier == Modifier::Linear
        && FORMATS.contains(&buf.format().code)
}

type Rect = [i32; 4];
type Params = [Rect; 7];
const BYTES: u32 = std::mem::size_of::<Params>() as u32;
fn bytes(p: &Params) -> &[u8] {
    // SAFETY: nested i32 arrays have no padding. Borrow is tied to the input.
    unsafe { std::slice::from_raw_parts(p.as_ptr().cast(), BYTES as usize) }
}

struct Gpu {
    device: ash::Device,
    fd: ash::khr::external_memory_fd::Device,
    memory: vk::PhysicalDeviceMemoryProperties,
    family: u32,
}
impl Gpu {
    fn new(
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
        family: u32,
        node: &std::path::Path,
    ) -> Result<Self> {
        // SAFETY: all handles come from this device and its live parent instance.
        unsafe {
            let mut drm = vk::PhysicalDeviceDrmPropertiesEXT::default();
            let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut drm);
            instance.get_physical_device_properties2(physical, &mut properties);
            let id = std::fs::metadata(node)?.rdev();
            if drm.has_render == 0
                || drm.render_major != libc::major(id) as i64
                || drm.render_minor != libc::minor(id) as i64
            {
                return Err("Vulkan and KMS GPU mismatch".into());
            }
            let query = vk::PhysicalDeviceExternalBufferInfo::default()
                .usage(vk::BufferUsageFlags::STORAGE_BUFFER)
                .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
            let mut result = vk::ExternalBufferProperties::default();
            instance.get_physical_device_external_buffer_properties(physical, &query, &mut result);
            let f = result.external_memory_properties.external_memory_features;
            if !f.contains(vk::ExternalMemoryFeatureFlags::IMPORTABLE)
                || f.contains(vk::ExternalMemoryFeatureFlags::DEDICATED_ONLY)
            {
                return Err("Linear buffer import unsupported".into());
            }
            Ok(Self {
                device: device.clone(),
                fd: ash::khr::external_memory_fd::Device::new(instance, device),
                memory: instance.get_physical_device_memory_properties(physical),
                family,
            })
        }
    }
    fn ownership(&self, cmd: vk::CommandBuffer, bindings: [&api::Buffer; 6], acquire: bool) {
        let mut barriers = [vk::BufferMemoryBarrier::default(); 4];
        let mut n = 0;
        for i in [0, 2, 3, 4] {
            if std::ptr::eq(bindings[i], bindings[1]) {
                continue;
            }
            let access = if i == 0 {
                vk::AccessFlags::SHADER_WRITE
            } else {
                vk::AccessFlags::SHADER_READ
            };
            let (src, dst, read, write) = if acquire {
                (
                    vk::QUEUE_FAMILY_EXTERNAL,
                    self.family,
                    vk::AccessFlags::empty(),
                    access,
                )
            } else {
                (
                    self.family,
                    vk::QUEUE_FAMILY_EXTERNAL,
                    access,
                    vk::AccessFlags::empty(),
                )
            };
            barriers[n] = vk::BufferMemoryBarrier::default()
                .buffer(bindings[i].raw)
                .size(vk::WHOLE_SIZE)
                .src_queue_family_index(src)
                .dst_queue_family_index(dst)
                .src_access_mask(read)
                .dst_access_mask(write);
            n += 1;
        }
        // SAFETY: recording on this device, imported ranges remain bound until the fence.
        unsafe {
            self.device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[],
                &barriers[..n],
                &[],
            );
        }
    }
}

#[derive(Clone, Default, PartialEq)]
struct LayerState {
    rect: Rect,
    source: Option<(WeakDmabuf, CommitCounter)>,
}
#[derive(Clone, Default, PartialEq)]
struct Frame {
    layers: [LayerState; 3],
    cursor: Rect,
    effects: i32,
}
fn surface(s: &WlSurface, location: Pt) -> Result<LayerState> {
    with_renderer_surface_state(s, |state| {
        let Some(buffer) = state.buffer() else {
            return Ok(LayerState::default());
        };
        let dma = smithay::wayland::dmabuf::get_dmabuf(buffer)
            .map_err(|_| "Vulkan lab requires DMA-BUF clients")?;
        if !supported(dma)
            || state.buffer_scale() != 1
            || state.buffer_transform() != Transform::Normal
            || state.surface_size() != state.buffer_size()
        {
            return Err("Unsupported lab surface".into());
        }
        Ok(LayerState {
            rect: [
                location.x,
                location.y,
                dma.width() as i32,
                dma.height() as i32,
            ],
            source: Some((dma.weak(), state.current_commit())),
        })
    })
    .unwrap_or(Ok(LayerState::default()))
}
impl Frame {
    fn read(app: &App) -> Result<Self> {
        let mut layers: [LayerState; 3] = Default::default();
        let map = layer_map_for_output(&app.output);
        for l in map.layers() {
            let index = match l.namespace() {
                "luma-panel" => 0,
                "luma-dock" => 1,
                _ => return Err("Unsupported lab layer".into()),
            };
            if let Some(rect) = map.layer_geometry(l) {
                layers[index] = surface(l.wl_surface(), rect.loc)?;
            }
        }
        let [_, _, w, h] = layers[1].rect;
        if w != 0 && !(32..=72).any(|n| dock_layout::width(n) == w && dock_layout::height(n) == h) {
            return Err("Unexpected Dock dimensions".into());
        }
        for w in app.current.space.elements() {
            let loc = app
                .current
                .space
                .element_location(w)
                .ok_or("missing Notes location")?
                - w.geometry().loc;
            let window = surface(top(w).wl_surface(), loc)?;
            // A toplevel can be announced before its app ID and first buffer.
            if window.source.is_none() {
                continue;
            }
            if layers[2].source.is_some()
                || app_id(w) != "org.luma.Notes"
                || app.current.full.is_some()
            {
                return Err(
                    format!("Trial supports one Notes window, received {}", app_id(w)).into(),
                );
            }
            layers[2] = window;
        }
        Ok(Self {
            layers,
            cursor: [
                app.pointer.x.round() as i32,
                app.pointer.y.round() as i32,
                24,
                28,
            ],
            effects: app.effects.glass as i32 + 2 * app.effects.shadows as i32,
        })
    }
    fn damage(&self, previous: Option<&Frame>) -> Rect {
        let full = [0, 0, 1920, 1080];
        let Some(old) = previous else { return full };
        if self.effects != old.effects {
            return full;
        }
        let (mut x, mut y, mut right, mut bottom) = (1920, 1080, 0, 0);
        let mut add = |[a, b, w, h]: Rect, pad: i32| {
            if w == 0 || h == 0 {
                return;
            }
            x = x.min((a - pad).max(0));
            y = y.min((b - pad).max(0));
            right = right.max((a + w + pad).min(1920));
            bottom = bottom.max((b + h + pad).min(1080));
        };
        if self.cursor != old.cursor {
            add(old.cursor, 0);
            add(self.cursor, 0);
        }
        for (i, (a, b)) in self.layers.iter().zip(&old.layers).enumerate() {
            if a != b {
                let pad = if i == 2 { 56 } else { 0 };
                add(a.rect, pad);
                add(b.rect, pad);
            }
        }
        [x, y, (right - x).max(0), (bottom - y).max(0)]
    }
}

pub struct Trial {
    images: HashMap<WeakDmabuf, api::Buffer>,
    sky: api::Buffer,
    arrow: api::Buffer,
    frames: [Option<Frame>; 2],
    engine: api::Engine,
}
impl Trial {
    pub fn new(node: &std::path::Path, w: i32, h: i32, scale: f64) -> Result<Self> {
        if (w, h) != (1920, 1080) || scale != 1. {
            return Err("HDMI trial requires 1920x1080 at 1x".into());
        }
        let path =
            PathBuf::from(std::env::var_os("LUMA_BACKGROUND_RGBA").ok_or("missing background")?);
        let engine = api::Engine::new(node)?;
        let sky = engine.buffer(Allocation::upload(
            &engine.gpu,
            &wallpaper::pixels(&path, w, h)?,
        )?);
        let arrow = engine.buffer(Allocation::upload(&engine.gpu, &monitor::cursor_pixels())?);
        wallpaper::release_staging_pages();
        Ok(Self {
            images: HashMap::new(),
            sky,
            arrow,
            frames: Default::default(),
            engine,
        })
    }
    /// Returns false when the output was lost and the scene must be drawn again.
    pub fn draw(&mut self, app: &App, monitor: &mut monitor::Monitor) -> Result<bool> {
        let frame = Frame::read(app)?;
        if monitor.starting() {
            self.frames = Default::default();
        }
        if self.frames[0].as_ref() == Some(&frame) {
            return Ok(true);
        }
        let damage = frame.damage(self.frames[1].as_ref());
        let output = monitor.back(0);
        if !supported(output) || output.format().code != Fourcc::Xrgb8888 {
            return Err(format!(
                "Expected linear XR24 scanout, received {:?} {} planes, stride {:?}",
                output.format(),
                output.num_planes(),
                output.strides().next()
            )
            .into());
        }
        let mut keys = [Some(output.weak()), None, None, None];
        let mut stride = [0; 4];
        let mut flags = frame.effects;
        for (i, layer) in frame.layers.iter().enumerate() {
            if let Some((key, _)) = &layer.source {
                keys[i + 1] = Some(key.clone());
            }
        }
        self.images.retain(|key, _| !key.is_gone());
        for (i, key) in keys.iter().enumerate() {
            let Some(key) = key else { continue };
            let dma = key.upgrade().ok_or("expired DMA-BUF")?;
            if i != 0 {
                memory::wait(&dma)?;
            }
            let pitch = dma.strides().next().unwrap() as i32 / 4;
            stride[i] = if i > 0 && matches!(dma.format().code, Fourcc::Argb8888 | Fourcc::Xrgb8888)
            {
                -pitch
            } else {
                pitch
            };
            if i > 0 && matches!(dma.format().code, Fourcc::Xrgb8888 | Fourcc::Xbgr8888) {
                flags |= 1 << (i + 1);
            }
            if !self.images.contains_key(key) {
                let buf = self
                    .engine
                    .buffer(Allocation::import(&self.engine.gpu, &dma)?);
                self.images.insert(key.clone(), buf);
            }
        }
        let binding = |i: usize| {
            keys[i]
                .as_ref()
                .map(|k| &self.images[k])
                .unwrap_or(&self.sky)
        };
        let params = [
            [1920, 1080, stride[0], flags],
            frame.layers[0].rect,
            frame.layers[1].rect,
            frame.layers[2].rect,
            [stride[1], stride[2], stride[3], dock_layout::RADIUS as i32],
            [
                frame.cursor[0],
                frame.cursor[1],
                dock_layout::HEADROOM,
                dock_layout::GUTTER,
            ],
            damage,
        ];
        if damage[2] > 0 && damage[3] > 0 {
            self.engine.draw(
                [
                    binding(0),
                    &self.sky,
                    binding(1),
                    binding(2),
                    binding(3),
                    &self.arrow,
                ],
                &params,
            )?;
        }
        let shown = monitor.present(0)?;
        self.frames[1] = self.frames[0].take();
        self.frames[0] = Some(frame);
        Ok(shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn damage_tracks_the_actual_back_buffer() {
        let mut frame = Frame::default();
        assert_eq!(frame.damage(None), [0, 0, 1920, 1080]);
        assert_eq!(frame.damage(Some(&frame))[2], 0);
        let previous = frame.clone();
        frame.layers[2].rect = [-8, 500, 844, 514];
        assert_eq!(frame.damage(Some(&previous)), [0, 444, 892, 626]);
        frame.effects = 3;
        assert_eq!(frame.damage(Some(&previous)), [0, 0, 1920, 1080]);
        assert_eq!(BYTES, 112);
    }
}
