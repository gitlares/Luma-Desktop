//! Native print jobs. Only new documents are composed here. Existing PDFs
//! belong on the byte-preserving portal path. No UI or PDF engine required.
use crate::delivery::{MAX_JOB, title};
use std::{
    io::{self, ErrorKind, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::Duration,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paper {
    A4,
    #[default]
    Letter,
    Legal,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub paper: Paper,
    pub landscape: bool,
    pub scale: u8,
    pub per_sheet: u8,
    pub monochrome: bool,
    /// Inclusive one-based logical pages, ascending. Empty means all.
    pub pages: Vec<(u32, u32)>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            paper: Paper::Letter,
            landscape: false,
            scale: 100,
            per_sheet: 1,
            monochrome: false,
            pages: vec![],
        }
    }
}
impl Layout {
    pub fn points(&self) -> (f32, f32) {
        let (w, h) = match self.paper {
            Paper::A4 => (210. * 72. / 25.4, 297. * 72. / 25.4),
            Paper::Letter => (612., 792.),
            Paper::Legal => (612., 1008.),
        };
        if self.landscape { (h, w) } else { (w, h) }
    }
    pub fn validate(&self) -> io::Result<()> {
        let mut last = 0;
        if !matches!(self.scale, 75 | 90 | 100 | 125)
            || !matches!(self.per_sheet, 1 | 2 | 4 | 6)
            || self.pages.len() > 64
            || self.pages.iter().any(|&(a, b)| {
                let bad = a <= last || b < a || b > 99999;
                last = b;
                bad
            })
        {
            return Err(ErrorKind::InvalidInput.into());
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Cancelled,
    Submitted,
}

pub fn socket() -> io::Result<PathBuf> {
    Ok(std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or(ErrorKind::NotFound)?
        .join("luma-print.sock"))
}

#[derive(Default)]
struct State {
    connection: Option<UnixStream>,
    stopped: bool,
    outcome: Option<io::Result<Outcome>>,
    wake: Option<std::task::Waker>,
}
#[derive(Default)]
struct Job(std::sync::Arc<std::sync::Mutex<State>>);
impl Drop for Job {
    fn drop(&mut self) {
        let mut state = self.0.lock().unwrap();
        state.stopped = true;
        if let Some(stream) = state.connection.take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// Submit a new document snapshot. Rendering and waiting for user input run
/// on a short-lived job thread. Dropping the future disconnects the producer.
/// InvalidInput denotes unavailable logical pages. Only the panel controls
/// the destination. Do not supply an existing PDF to this composition API.
pub async fn submit(
    name: String,
    render: impl FnMut(&Layout) -> io::Result<Vec<u8>> + Send + 'static,
) -> io::Result<Outcome> {
    let job = Job::default();
    let shared = job.0.clone();
    std::thread::Builder::new()
        .name("print-compose".into())
        .spawn(move || {
            let result = (|| {
                let stream = UnixStream::connect(socket()?)?;
                {
                    let mut state = shared.lock().unwrap();
                    if state.stopped {
                        return Ok(Outcome::Cancelled);
                    }
                    state.connection = Some(stream.try_clone()?);
                }
                run(stream, &name, render)
            })();
            let mut state = shared.lock().unwrap();
            state.outcome = Some(result);
            let wake = state.wake.take();
            drop(state);
            if let Some(w) = wake {
                w.wake()
            }
        })?;
    std::future::poll_fn(|cx| {
        let mut state = job.0.lock().unwrap();
        if let Some(result) = state.outcome.take() {
            return std::task::Poll::Ready(result);
        }
        state.wake = Some(cx.waker().clone());
        std::task::Poll::Pending
    })
    .await
}
fn run(
    mut stream: UnixStream,
    name: &str,
    mut render: impl FnMut(&Layout) -> io::Result<Vec<u8>>,
) -> io::Result<Outcome> {
    stream.set_read_timeout(Some(Duration::from_secs(660)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let name = title(name);
    stream.write_all(b"LPR1")?;
    stream.write_all(&[name.len() as u8])?;
    stream.write_all(name.as_bytes())?;
    loop {
        let mut op = [0];
        stream.read_exact(&mut op)?;
        match op[0] {
            0 => return Ok(Outcome::Cancelled),
            1 => return Ok(Outcome::Submitted),
            2 => {}
            _ => return Err(ErrorKind::Other.into()),
        }
        let mut fields = [0; 6];
        stream.read_exact(&mut fields)?;
        let [media, landscape, scale, per_sheet, mono, n] = fields;
        let paper = match media {
            1 => Paper::A4,
            2 => Paper::Letter,
            3 => Paper::Legal,
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        let mut pages = Vec::new();
        for _ in 0..n {
            let mut item = [0; 8];
            stream.read_exact(&mut item)?;
            pages.push((
                u32::from_le_bytes(item[..4].try_into().unwrap()),
                u32::from_le_bytes(item[4..].try_into().unwrap()),
            ));
        }
        let layout = Layout {
            paper,
            landscape: landscape != 0,
            scale,
            per_sheet,
            monochrome: mono != 0,
            pages,
        };
        layout.validate()?;
        match render(&layout) {
            Ok(data)
                if (6..=MAX_JOB).contains(&(data.len() as u64)) && data.starts_with(b"%PDF-") =>
            {
                stream.write_all(&(data.len() as u64).to_le_bytes())?;
                stream.write_all(&data)?;
            }
            Err(e) if e.kind() == ErrorKind::InvalidInput => {
                stream.write_all(&1u64.to_le_bytes())?
            }
            _ => stream.write_all(&0u64.to_le_bytes())?,
        }
    }
}

/// Panel side of the versioned protocol.
pub struct Session(pub UnixStream);
impl Session {
    pub fn begin(&mut self) -> io::Result<String> {
        let mut header = [0; 5];
        self.0.read_exact(&mut header)?;
        if &header[..4] != b"LPR1" || header[4] > 160 {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut name = vec![0; header[4] as usize];
        self.0.read_exact(&mut name)?;
        Ok(title(&String::from_utf8_lossy(&name)))
    }
    pub fn request(&mut self, l: &Layout) -> io::Result<u64> {
        l.validate()?;
        let media = match l.paper {
            Paper::A4 => 1,
            Paper::Letter => 2,
            Paper::Legal => 3,
        };
        self.0.write_all(&[
            2,
            media,
            l.landscape as u8,
            l.scale,
            l.per_sheet,
            l.monochrome as u8,
            l.pages.len() as u8,
        ])?;
        for (a, b) in &l.pages {
            self.0.write_all(&a.to_le_bytes())?;
            self.0.write_all(&b.to_le_bytes())?;
        }
        let mut size = [0; 8];
        self.0.read_exact(&mut size)?;
        match u64::from_le_bytes(size) {
            n @ (0 | 1 | 6..=MAX_JOB) => Ok(n),
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }
    pub fn finish(&mut self, result: io::Result<Outcome>) -> io::Result<()> {
        self.0.write_all(&[match result {
            Ok(Outcome::Cancelled) => 0,
            Ok(Outcome::Submitted) => 1,
            Err(_) => 3,
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_round_trip_recovers_from_a_missing_page() {
        let (a, b) = UnixStream::pair().unwrap();
        let layout = Layout {
            paper: Paper::A4,
            landscape: true,
            scale: 90,
            per_sheet: 4,
            monochrome: true,
            pages: vec![(2, 3), (5, 5)],
        };
        let wanted = layout.clone();
        let client = std::thread::spawn(move || {
            run(a, "/private/report.pdf", |options| {
                if options.pages == [(99, 99)] {
                    return Err(ErrorKind::InvalidInput.into());
                }
                assert_eq!(options, &wanted);
                Ok(b"%PDF-test".to_vec())
            })
        });
        let mut panel = Session(b);
        assert_eq!(panel.begin().unwrap(), "report");
        assert_eq!(
            panel
                .request(&Layout {
                    pages: vec![(99, 99)],
                    ..Layout::default()
                })
                .unwrap(),
            1
        );
        assert_eq!(panel.request(&layout).unwrap(), 9);
        let mut bytes = [0; 9];
        panel.0.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"%PDF-test");
        panel.finish(Ok(Outcome::Submitted)).unwrap();
        assert_eq!(client.join().unwrap().unwrap(), Outcome::Submitted);
    }
    #[test]
    fn cancellation_never_requires_a_render() {
        let (a, b) = UnixStream::pair().unwrap();
        let client = std::thread::spawn(move || run(a, "draft", |_| panic!("unexpected render")));
        let mut panel = Session(b);
        panel.begin().unwrap();
        panel.finish(Ok(Outcome::Cancelled)).unwrap();
        assert_eq!(client.join().unwrap().unwrap(), Outcome::Cancelled);
    }
    #[test]
    fn reject_invalid_imposition() {
        for layout in [
            Layout {
                scale: 0,
                ..Layout::default()
            },
            Layout {
                per_sheet: 3,
                ..Layout::default()
            },
            Layout {
                pages: vec![(2, 4), (4, 5)],
                ..Layout::default()
            },
        ] {
            assert!(layout.validate().is_err());
        }
    }
}
