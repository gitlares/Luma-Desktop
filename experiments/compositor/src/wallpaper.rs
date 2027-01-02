//! Only accept finished, output-sized pixels. No decoders or subprocesses in the render loop.
use super::*;
use std::{fs, io::Read, os::unix::fs::OpenOptionsExt, path::Path};

#[cfg(not(feature = "vulkan-lab"))]
fn load(renderer: &mut GlesRenderer, path: &Path, size: (i32, i32)) -> Result<Paper> {
    let bytes = pixels(path, size.0, size.1)?;
    let texture = upload(renderer, &bytes, size, true)?;
    Ok(Paper { texture, size })
}
#[cfg(not(feature = "vulkan-lab"))]
pub(super) fn upload(
    renderer: &mut GlesRenderer,
    bytes: &[u8],
    size: (i32, i32),
    opaque: bool,
) -> Result<TextureRenderBuffer<GlesTexture>> {
    Ok(TextureRenderBuffer::from_memory(
        renderer,
        bytes,
        Fourcc::Abgr8888,
        size,
        false,
        1,
        Transform::Normal,
        opaque.then(|| vec![Rectangle::from_size(size.into())]),
    )?)
}

// glibc can keep a full temporary image in the heap after the upload.
// Never run this on normal frames, mouse motion or idle timers.
pub(super) fn release_staging_pages() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: glibc accepts zero padding and requires no caller-owned pointers.
    unsafe {
        libc::malloc_trim(0);
    }
}

pub(super) fn pixels(path: &Path, width: i32, height: i32) -> Result<Vec<u8>> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let length = width as usize * height as usize * 4;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() != length as u64 {
        return Err("Unexpected wallpaper size".into());
    }
    let mut bytes = Vec::with_capacity(length + 1);
    file.take(length as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() != length || bytes.chunks_exact(4).any(|px| px[3] != 255) {
        return Err("Expected opaque RGBA at output resolution".into());
    }
    Ok(bytes)
}

/// The launcher prepares the picture before the output is known for certain.
#[cfg(not(feature = "vulkan-lab"))]
pub(super) fn prepared_size(output: (i32, i32)) -> (i32, i32) {
    std::env::var("LUMA_WALLPAPER_SIZE")
        .ok()
        .and_then(|s| display::dimensions(&s).ok())
        .unwrap_or(output)
}

/// The centered part of a picture that fills an output of another shape.
#[cfg(any(not(feature = "vulkan-lab"), test))]
pub(super) fn cover(picture: (i32, i32), output: (i32, i32)) -> [f64; 4] {
    let (pw, ph) = (f64::from(picture.0), f64::from(picture.1));
    let (ow, oh) = (f64::from(output.0), f64::from(output.1));
    let zoom = (ow / pw).max(oh / ph);
    let (w, h) = (ow / zoom, oh / zoom);
    [(pw - w) / 2., (ph - h) / 2., w, h]
}

#[cfg(not(feature = "vulkan-lab"))]
pub(super) struct Paper {
    pub texture: TextureRenderBuffer<GlesTexture>,
    pub size: (i32, i32),
}

/// Rows kept for the menu bar, which picks dark or light text from them.
#[cfg(not(feature = "vulkan-lab"))]
const TOP: usize = 32;

/// The current picture, once for each size in use. The first one belongs to the main display.
#[cfg(not(feature = "vulkan-lab"))]
#[derive(Default)]
pub(super) struct Papers {
    list: Vec<Paper>,
    used: Vec<(i32, i32)>,
    asked: Vec<(i32, i32)>,
}
#[cfg(not(feature = "vulkan-lab"))]
impl Papers {
    pub fn load(
        &mut self,
        renderer: &mut GlesRenderer,
        path: &Path,
        size: (i32, i32),
    ) -> Result<()> {
        self.list.push(load(renderer, path, size)?);
        Ok(())
    }
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
    /// The picture made for a size, or another one to scale meanwhile.
    pub fn best(&self, size: (i32, i32)) -> Option<&Paper> {
        let exact = self.list.iter().find(|p| p.size == size);
        exact.or(self.list.first())
    }
    /// Show a picture that Settings left at the size of the main display.
    pub fn replace(&mut self, app: &mut App, name: &str, size: (i32, i32)) -> bool {
        let done = self.accept(app, name, &format!("next-{name}.rgba"), size);
        if let Err(e) = &done {
            eprintln!("Wallpaper not changed: {e}");
            return false;
        }
        self.list.retain(|p| p.size == size);
        self.ask(app);
        true
    }
    fn accept(&mut self, app: &mut App, name: &str, file: &str, size: (i32, i32)) -> Result<()> {
        if !wallpapers::WALLPAPERS.contains(&name) {
            return Err("Invalid wallpaper".into());
        }
        let bytes = pixels(&app.runtime.join(file), size.0, size.1)?;
        let tmp = app.runtime.join("wall-active.tmp");
        fs::write(&tmp, name)?;
        match self.list.iter_mut().find(|p| p.size == size) {
            Some(paper) => {
                let area = Rectangle::from_size(size.into());
                paper.texture.update_from_memory(
                    &mut app.renderer,
                    &bytes,
                    area,
                    Some(vec![area]),
                )?;
            }
            None => {
                let texture = upload(&mut app.renderer, &bytes, size, true)?;
                self.list.push(Paper { texture, size });
            }
        }
        if self.used.first().is_none_or(|main| *main == size) {
            let rows = size.0 as usize * 4 * TOP.min(size.1 as usize);
            if let Err(e) = fs::write(app.runtime.join("wall-top.raw"), &bytes[..rows]) {
                eprintln!("Menu bar colors not updated: {e}");
            }
        }
        drop(bytes);
        release_staging_pages();
        app.dirty = true;
        fs::rename(tmp, app.runtime.join("wall-active"))?;
        Ok(())
    }
    /// Get ready for these output sizes. The main display comes first. Until each result
    /// arrives another size is scaled.
    pub fn prepare(&mut self, app: &App, sizes: &[(i32, i32)]) {
        self.used = sizes.to_vec();
        self.tidy();
        self.ask(app);
    }
    /// Release the sizes no display uses once all the others are here.
    fn tidy(&mut self) {
        let here = |s: &(i32, i32)| self.list.iter().any(|p| p.size == *s);
        if self.used.iter().all(here) {
            self.list.retain(|p| self.used.contains(&p.size));
        }
    }
    /// Render the current picture at the missing sizes, away from the render loop.
    fn ask(&mut self, app: &App) {
        let Some(tool) = std::env::var_os("LUMA_WALLPAPER_TOOL").filter(|_| !self.is_empty())
        else {
            return;
        };
        for &size in &self.used {
            if self.asked.contains(&size) || self.list.iter().any(|p| p.size == size) {
                continue;
            }
            self.asked.push(size);
            let (runtime, tool) = (app.runtime.clone(), tool.clone());
            std::thread::spawn(move || {
                let name = fs::read_to_string(runtime.join("wall-active")).unwrap_or_default();
                let (name, size) = (name.trim(), format!("{}x{}", size.0, size.1));
                let done = std::process::Command::new("sh")
                    .arg(tool)
                    .args(["--luma-resize", name, &size])
                    .status()
                    .is_ok_and(|s| s.success());
                if !done {
                    eprintln!("Wallpaper {name} not prepared for {size}");
                    return;
                }
                let message = format!("wallpaper-sized {size} {name}");
                let sent = UnixDatagram::unbound()
                    .and_then(|s| s.send_to(message.as_bytes(), runtime.join("luma-control")));
                if let Err(e) = sent {
                    eprintln!("Wallpaper not delivered: {e}");
                }
            });
        }
    }
    /// Use what `ask` left, unless the picture changed meanwhile.
    pub fn sized(&mut self, app: &mut App, message: &str) {
        let Some((text, name)) = message.split_once(' ') else {
            return;
        };
        let Ok(size) = display::dimensions(text) else {
            return;
        };
        self.asked.retain(|s| *s != size);
        let file = format!("sized-{text}.rgba");
        let active = fs::read_to_string(app.runtime.join("wall-active"));
        if active.is_ok_and(|a| a.trim() == name) && self.used.contains(&size) {
            match self.accept(app, name, &file, size) {
                Ok(()) => app.notify_panel("preferences"),
                // Do not ask again for something that cannot be read.
                Err(e) => {
                    eprintln!("Wallpaper not resized: {e}");
                    self.asked.push(size);
                }
            }
            self.tidy();
        }
        let _ = fs::remove_file(app.runtime.join(file));
        self.ask(app);
    }
}

#[test]
fn another_shape_keeps_proportions_and_center() {
    assert_eq!(cover((1920, 1080), (1920, 1080)), [0., 0., 1920., 1080.]);
    assert_eq!(cover((1600, 1000), (800, 400)), [0., 100., 1600., 800.]);
    assert_eq!(cover((1600, 800), (800, 800)), [400., 0., 800., 800.]);
}
