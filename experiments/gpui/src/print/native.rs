//! The application owns its source. The panel retains only the last complete
//! output and never tells the producer which file or printer the user chose.
use super::*;
use luma_pdf::print::{Layout, Outcome, Session};
use std::sync::{atomic::AtomicUsize, mpsc};

pub(super) type ResultFile = Result<Arc<fs::File>, io::ErrorKind>;
pub(super) enum Event {
    Render(Layout, Arc<Slot<ResultFile>>),
    Finish(Option<Target>),
}

pub(super) fn listen(inbox: Inbox) -> io::Result<()> {
    use std::os::unix::fs::FileTypeExt;
    let path = luma_pdf::print::socket()?;
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_socket())
    {
        if UnixStream::connect(&path).is_ok() {
            return Err(io::ErrorKind::AddrInUse.into());
        }
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(path)?;
    std::thread::Builder::new()
        .name("print-native".into())
        .spawn(move || {
            static ACTIVE: AtomicUsize = AtomicUsize::new(0);
            for stream in listener.incoming().flatten() {
                if ACTIVE.load(Ordering::Relaxed) >= 8 {
                    continue;
                }
                let inbox = inbox.clone();
                ACTIVE.fetch_add(1, Ordering::Relaxed);
                if std::thread::Builder::new()
                    .name("print-job".into())
                    .spawn(move || {
                        let _ = serve(Session(stream), &inbox);
                        ACTIVE.fetch_sub(1, Ordering::Relaxed);
                    })
                    .is_err()
                {
                    ACTIVE.fetch_sub(1, Ordering::Relaxed);
                }
            }
        })?;
    Ok(())
}

fn serve(mut session: Session, inbox: &Inbox) -> io::Result<()> {
    session.0.set_read_timeout(Some(Duration::from_secs(5)))?;
    session.0.set_write_timeout(Some(Duration::from_secs(5)))?;
    let name = session.begin()?;
    session.0.set_read_timeout(Some(Duration::from_secs(60)))?;
    let (tx, rx) = mpsc::channel();
    let cancel = Cancel::new();
    inbox
        .send(Prompt {
            name,
            printers: portal::printers(),
            parent: String::new(),
            preview: Preview::Native(tx.clone()),
            cancel: cancel.clone(),
            reply: Arc::new(move |v| {
                let _ = tx.send(Event::Finish(v));
            }),
        })
        .map_err(|_| io::ErrorKind::WouldBlock)?;
    let result = process(&mut session, rx, &cancel, &runtime()?);
    if result.is_err() {
        cancel.stop()
    }
    session.finish(result)
}

fn process(
    session: &mut Session,
    rx: mpsc::Receiver<Event>,
    cancel: &Cancel,
    dir: &std::path::Path,
) -> io::Result<Outcome> {
    let mut current = None;
    let mut idle = std::time::Instant::now();
    loop {
        let event = match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(e) => e,
            Err(mpsc::RecvTimeoutError::Timeout) if idle.elapsed() < Duration::from_secs(600) => {
                session.0.set_nonblocking(true)?;
                let check = session.0.read(&mut [0]);
                session.0.set_nonblocking(false)?;
                if check.is_err_and(|e| e.kind() == io::ErrorKind::WouldBlock) {
                    continue;
                }
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            _ => return Err(io::ErrorKind::TimedOut.into()),
        };
        match event {
            Event::Render(layout, reply) => {
                current = None;
                let result = match session.request(&layout)? {
                    0 => Err(io::ErrorKind::InvalidData),
                    1 => Err(io::ErrorKind::InvalidInput),
                    bytes => {
                        let file = Arc::new(receive_preview(&mut session.0, bytes, dir)?);
                        current = Some((layout, file.clone()));
                        Ok(file)
                    }
                };
                let _ = reply.send(result);
                idle = std::time::Instant::now();
            }
            Event::Finish(None) => return Ok(Outcome::Cancelled),
            Event::Finish(Some(mut target)) => {
                let (layout, file) = current.ok_or(io::ErrorKind::InvalidData)?;
                let opts = match &mut target {
                    Target::Pdf(_, o) | Target::Printer(_, o) => o,
                    _ => return Err(io::ErrorKind::InvalidInput.into()),
                };
                if opts.native().as_ref() != Some(&layout) {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                *opts = std::mem::take(opts).composed();
                portal::deliver_file(target, file.try_clone()?, cancel)?;
                return Ok(Outcome::Submitted);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Cancel, Destination, Event, Layout, Options, Outcome, Read, Session, Slot, Target,
        UnixStream, Write, fs, io, mpsc, process,
    };
    // Exercise the real transport and delivery boundary without a printer.
    #[test]
    fn only_the_final_matching_preview_can_be_published() {
        let dir = std::env::temp_dir().join(format!("print-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for stale in [true, false] {
            let path = dir.join("printed.pdf");
            let (mut client, panel) = UnixStream::pair().unwrap();
            let producer = std::thread::spawn(move || {
                for (wide, bytes) in [(0, b"%PDF-first"), (1, b"%PDF-final")] {
                    let mut request = [0; 7];
                    client.read_exact(&mut request).unwrap();
                    assert_eq!(request, [2, 2, wide, 100, 1, 0, 0]);
                    client
                        .write_all(&(bytes.len() as u64).to_le_bytes())
                        .unwrap();
                    client.write_all(bytes).unwrap();
                }
            });
            let (tx, rx) = mpsc::channel();
            for landscape in [false, true] {
                tx.send(Event::Render(
                    Layout {
                        landscape,
                        ..Layout::default()
                    },
                    Slot::new(),
                ))
                .unwrap();
            }
            let options = Options {
                orientation: if stale { 1 } else { 2 },
                ..Options::default()
            };
            let dest = Destination::inspect(path.clone()).unwrap();
            tx.send(Event::Finish(Some(Target::Pdf(dest, options))))
                .unwrap();
            let outcome = process(&mut Session(panel), rx, &Cancel::new(), &dir);
            producer.join().unwrap();
            if stale {
                assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidInput);
                assert!(!path.exists());
            } else {
                assert_eq!(outcome.unwrap(), Outcome::Submitted);
                assert_eq!(fs::read(&path).unwrap(), b"%PDF-final");
                fs::remove_file(path).unwrap();
            }
        }
        fs::remove_dir(dir).unwrap();
    }
}
