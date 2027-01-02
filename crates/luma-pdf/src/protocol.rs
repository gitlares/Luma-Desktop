//! One request per process. stdin is the source file. stdout carries three
//! little-endian u32 fields (pages, width, height), then opaque BGRA pixels.
use std::io::{self, ErrorKind};

pub const MAX_FILE: u64 = 128 * 1024 * 1024;
pub const MAX_EDGE: u32 = 4096;
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

pub fn size(w: u32, h: u32) -> io::Result<usize> {
    if !(1..=MAX_EDGE).contains(&w)
        || !(1..=MAX_EDGE).contains(&h)
        || (w * h) as usize > MAX_BYTES / 4
    {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok((w * h * 4) as usize)
}
