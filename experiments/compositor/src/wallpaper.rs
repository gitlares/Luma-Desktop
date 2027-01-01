//! Only accept finished, output-sized pixels. No decoders or subprocesses in the render loop.
use super::*;
use std::{fs, io::Read, os::unix::fs::OpenOptionsExt, path::Path};

pub(super) fn load(
    renderer: &mut GlesRenderer,
    path: &Path,
    width: i32,
    height: i32,
) -> Result<TextureBuffer<GlesTexture>> {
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
    Ok(TextureBuffer::from_memory(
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

pub(super) fn replace(
    app: &mut App,
    current: &mut Option<TextureBuffer<GlesTexture>>,
    name: &str,
    width: i32,
    height: i32,
) -> Result<()> {
    if current.is_none() || !wallpapers::WALLPAPERS.contains(&name) {
        return Err("Invalid wallpaper".into());
    }
    let path = app.runtime.join(format!("next-{name}.rgba"));
    let next = load(&mut app.renderer, &path, width, height)?;
    let tmp = app.runtime.join("wall-active.tmp");
    fs::write(&tmp, name)?;
    fs::rename(tmp, app.runtime.join("wall-active"))?;
    *current = Some(next);
    app.dirty = true;
    Ok(())
}
