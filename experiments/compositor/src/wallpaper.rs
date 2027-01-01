//! Only accept finished, output-sized pixels. No decoders or subprocesses in the render loop.
use super::*;
use std::{fs, io::Read, os::unix::fs::OpenOptionsExt, path::Path};

#[cfg(not(feature = "vulkan-lab"))]
pub(super) fn load(
    renderer: &mut GlesRenderer,
    path: &Path,
    width: i32,
    height: i32,
) -> Result<TextureRenderBuffer<GlesTexture>> {
    let bytes = pixels(path, width, height)?;
    Ok(TextureRenderBuffer::from_memory(
        renderer,
        &bytes,
        Fourcc::Abgr8888,
        (width, height),
        false,
        1,
        Transform::Normal,
        Some(vec![Rectangle::from_size((width, height).into())]),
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

#[cfg(not(feature = "vulkan-lab"))]
pub(super) fn replace(
    app: &mut App,
    current: &mut Option<TextureRenderBuffer<GlesTexture>>,
    name: &str,
    width: i32,
    height: i32,
) -> Result<()> {
    let texture = current.as_mut().ok_or("Missing wallpaper")?;
    if !wallpapers::WALLPAPERS.contains(&name) {
        return Err("Invalid wallpaper".into());
    }
    let path = app.runtime.join(format!("next-{name}.rgba"));
    let bytes = pixels(&path, width, height)?;
    let area = Rectangle::from_size((width, height).into());
    let tmp = app.runtime.join("wall-active.tmp");
    fs::write(&tmp, name)?;
    texture.update_from_memory(&mut app.renderer, &bytes, area, Some(vec![area]))?;
    drop(bytes);
    release_staging_pages();
    app.dirty = true;
    fs::rename(tmp, app.runtime.join("wall-active"))?;
    Ok(())
}
