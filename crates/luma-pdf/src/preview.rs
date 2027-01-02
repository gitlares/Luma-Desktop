//! Blocking, read-only page service. Call from a background executor.
use crate::protocol::*;
use std::{
    fs::File,
    io::{self, ErrorKind, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
};

pub struct Page {
    pub pages: u32,
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Cancellation is sticky and scoped to a single request.
#[derive(Clone, Default)]
pub struct Request(Arc<Mutex<State>>);
#[derive(Default)]
struct State {
    cancelled: bool,
    child: Option<Child>,
}
impl Request {
    #[cfg(feature = "viewer")]
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn cancel(&self) {
        let mut s = self.0.lock().unwrap();
        s.cancelled = true;
        if let Some(c) = s.child.as_mut() {
            let _ = c.kill();
        }
    }

    /// Render one zero-based page fitted into a physical pixel box.
    pub fn render(self, path: &Path, page: u32, width: u32, height: u32) -> io::Result<Page> {
        let sibling = std::env::current_exe()?.with_file_name("luma-pdf-worker");
        let program = if sibling.is_file() {
            sibling
        } else {
            "/usr/lib/luma/experiments/gpui/target/release/luma-pdf-worker".into()
        };
        self.run(&program, path, page, width, height)
    }

    fn run(
        self,
        program: &Path,
        path: &Path,
        page: u32,
        width: u32,
        height: u32,
    ) -> io::Result<Page> {
        if !(1..=MAX_EDGE).contains(&width) || !(1..=MAX_EDGE).contains(&height) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let meta = path.metadata()?;
        if !meta.is_file() || meta.len() > MAX_FILE {
            return Err(ErrorKind::InvalidInput.into());
        }
        let file = File::open(path)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > MAX_FILE {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut stream = {
            let mut s = self.0.lock().unwrap();
            if s.cancelled || s.child.is_some() {
                return Err(ErrorKind::Interrupted.into());
            }
            let mut child = Command::new(program)
                .env_clear()
                .args([page, width, height].map(|n| n.to_string()))
                .stdin(file)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let stream = child.stdout.take().unwrap();
            s.child = Some(child);
            stream
        };
        let result = decode(&mut stream, page, width, height);
        drop(stream);
        let mut child = self.0.lock().unwrap().child.take().unwrap();
        if result.is_err() {
            let _ = child.kill();
        }
        let status = child.wait()?;
        if self.0.lock().unwrap().cancelled {
            return Err(ErrorKind::Interrupted.into());
        }
        if !status.success() {
            return Err(ErrorKind::InvalidData.into());
        }
        result
    }
}

fn decode(mut r: impl Read, index: u32, max_w: u32, max_h: u32) -> io::Result<Page> {
    let mut field = || {
        let mut n = [0; 4];
        r.read_exact(&mut n)?;
        Ok::<_, io::Error>(u32::from_le_bytes(n))
    };
    let (pages, width, height) = (field()?, field()?, field()?);
    if pages <= index || width > max_w || height > max_h {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut bgra = vec![0; size(width, height)?];
    r.read_exact(&mut bgra)?;
    Ok(Page {
        pages,
        width,
        height,
        bgra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "export")]
    #[test]
    #[ignore = "needs native Linux and a staged PDFium worker beside the test executable"]
    fn native_roundtrip() {
        use crate::export::{Run, create};
        let path = std::env::temp_dir().join(format!("luma-roundtrip-{}.pdf", std::process::id()));
        let run = Run {
            text: "Luma PDF · Información".into(),
            ..Default::default()
        };
        create(&path, &vec![vec![run]; 45]).unwrap();
        let before = std::fs::read(&path).unwrap();
        for (i, w, h) in [(0, 306, 396), (1, 612, 792), (0, 1224, 1584)] {
            let frame = Request::default().render(&path, i, w, h).unwrap();
            assert_eq!((frame.pages, frame.width, frame.height), (2, w, h));
            assert!(frame.bgra.iter().any(|p| *p < 128));
        }
        assert!(Request::default().render(&path, 2, 612, 792).is_err());
        let request = Request::default();
        request.cancel();
        assert_eq!(
            request.render(&path, 0, 306, 396).err().unwrap().kind(),
            ErrorKind::Interrupted
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::write(&path, b"invalid").unwrap();
        assert!(Request::default().render(&path, 0, 306, 396).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn untrusted_dimensions() {
        assert!(size(4096, 4096).is_err());
        assert!(size(u32::MAX, 0).is_err());
        let mut msg = Vec::new();
        for n in [1u32, 1, 1, 0xff112233] {
            msg.extend(n.to_le_bytes())
        }
        assert_eq!(decode(&msg[..], 0, 1, 1).unwrap().bgra, [51, 34, 17, 255]);
        assert!(decode(&msg[..], 1, 1, 1).is_err());
        assert!(decode(&msg[..13], 0, 1, 1).is_err());
    }
}
