//! Session adapters for the shared PDF destination dialog.
use super::*;
use crate::notifications::bus::Slot;
use luma_pdf::delivery::{Destination, MAX_JOB};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
mod capabilities;
mod dialog;
mod native;
mod options;
mod portal;
use options::Options;

enum Preview {
    Native(std::sync::mpsc::Sender<native::Event>),
    Unavailable,
    Spool,
    Prepare(usize),
    Ready(Arc<fs::File>, Option<PathBuf>),
}
enum Target {
    // A draft only. It never grants permission to write.
    Review(PathBuf, String, Options),
    Pdf(Destination, Options),
    Printer(String, Options),
}
struct Cancel {
    closed: AtomicBool,
    signal: Arc<Slot<()>>,
}
impl Cancel {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            closed: false.into(),
            signal: Slot::new(),
        })
    }
    fn stop(&self) {
        self.closed.store(true, Ordering::Release);
        let _ = self.signal.send(());
    }
    fn stopped(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
}
struct Prompt {
    parent: String,
    preview: Preview,
    name: String,
    printers: Vec<String>,
    cancel: Arc<Cancel>,
    reply: Arc<dyn Fn(Option<Target>) + Send + Sync>,
}
type Inbox = Arc<Slot<Prompt>>;

async fn choose(
    inbox: &Inbox,
    name: String,
    printers: Vec<String>,
    cancel: Arc<Cancel>,
    preview: Preview,
    parent: String,
) -> Option<Target> {
    let reply = Slot::new();
    inbox
        .send(Prompt {
            name,
            preview,
            parent,
            printers,
            cancel,
            reply: Arc::new({
                let reply = reply.clone();
                move |value| {
                    let _ = reply.send(value);
                }
            }),
        })
        .ok()?;
    reply.take().await
}

pub fn start(cx: &mut Context<Desk>) {
    if std::env::var("LUMA_PRIVATE_BUS").as_deref() != Ok("1") {
        return;
    }
    let inbox = Slot::new();
    portal::start(inbox.clone(), cx);
    if let Err(e) = native::listen(inbox.clone()) {
        eprintln!("Native print socket: {e}")
    }
    if let Err(e) = listen(inbox.clone()) {
        eprintln!("Luma PDF socket: {e}")
    }
    cx.spawn(async move |desk, cx| {
        loop {
            let prompt = inbox.take().await;
            let reply = prompt.reply.clone();
            if !desk
                .update(cx, |_, cx| dialog::open(prompt, cx))
                .unwrap_or(false)
            {
                reply(None);
            }
        }
    })
    .detach();
}

// A user-only link into this session's private runtime directory lets the
// already unprivileged CUPS backend find the live panel without a broker.
fn listen(inbox: Inbox) -> io::Result<()> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt, symlink};
    let Some(address) = std::env::var_os("LUMA_PDF_SOCKET").map(PathBuf::from) else {
        return Ok(());
    };
    let private =
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?);
    let base = address
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)?
        .metadata()?;
    if base.uid() != private.metadata()?.uid() || base.mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let path = private.join("luma-pdf.sock");
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_socket())
    {
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    if fs::read_link(&address).is_ok_and(|p| p != path && !p.exists()) {
        fs::remove_file(&address)?;
    }
    if fs::read_link(&address).ok().as_ref() != Some(&path) {
        symlink(&path, &address)?;
    }
    std::thread::Builder::new()
        .name("pdf-cups".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                if let Err(e) = cups(stream, &inbox) {
                    eprintln!("Luma PDF job: {e}")
                }
            }
        })?;
    Ok(())
}
fn cups(mut stream: UnixStream, inbox: &Inbox) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut len = [0; 2];
    stream.read_exact(&mut len)?;
    let len = u16::from_le_bytes(len) as usize;
    if len > 160 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut name = vec![0; len];
    stream.read_exact(&mut name)?;
    let mut size = [0; 8];
    stream.read_exact(&mut size)?;
    let bytes = u64::from_le_bytes(size);
    if !(6..=MAX_JOB).contains(&bytes) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let preview = if name.last() == Some(&b' ') {
        Preview::Spool
    } else {
        Preview::Unavailable
    };
    let name = luma_pdf::delivery::title(&String::from_utf8_lossy(&name));
    let target = cups_choose(&mut stream, inbox, name.clone(), preview)?;
    match target {
        Some(Target::Pdf(dest, _)) => {
            stream.write_all(&[1])?;
            dest.save(&mut stream, bytes, true, || false)?;
        }
        Some(Target::Review(draft, ..)) => {
            stream.write_all(&[3])?;
            let file = Arc::new(receive_preview(&mut stream, bytes, &runtime()?)?);
            let preview = Preview::Ready(file.clone(), Some(draft));
            let Some(Target::Pdf(dest, _)) = cups_choose(&mut stream, inbox, name, preview)? else {
                return stream.write_all(&[0]);
            };
            dest.save(&*file, bytes, true, || false)?;
        }
        _ => return stream.write_all(&[0]),
    }
    stream.write_all(&[2])
}

// The private runtime file is unlinked before writing any job data. Only
// the read-only descriptor survives, shared by preview and final delivery.
fn runtime() -> io::Result<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or(io::ErrorKind::NotFound.into())
}
fn receive_preview(
    stream: &mut UnixStream,
    bytes: u64,
    dir: &std::path::Path,
) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;

    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = dir.join(format!(
        ".print-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    let input = fs::File::open(&path);
    fs::remove_file(path)?;
    let input = input?;
    let mut header = [0; 5];
    stream.read_exact(&mut header)?;
    if &header != b"%PDF-" {
        return Err(io::ErrorKind::InvalidData.into());
    }
    out.write_all(&header)?;
    if io::copy(&mut stream.take(bytes - 5), &mut out)? != bytes - 5 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(input)
}
fn cups_choose(
    stream: &mut UnixStream,
    inbox: &Inbox,
    name: String,
    preview: Preview,
) -> io::Result<Option<Target>> {
    let cancel = Cancel::new();
    let (tx, rx) = std::sync::mpsc::channel();
    inbox
        .send(Prompt {
            name,
            printers: vec![],
            preview,
            parent: String::new(),
            cancel: cancel.clone(),
            reply: Arc::new(move |value| {
                let _ = tx.send(value);
            }),
        })
        .map_err(|_| io::ErrorKind::WouldBlock)?;
    // Before approval the backend sends no bytes. EOF means CUPS removed
    // the job. Limit the wait to the backend deadline even for a stalled peer.
    stream.set_read_timeout(Some(Duration::from_millis(200)))?;
    let start = std::time::Instant::now();
    let target = loop {
        match rx.try_recv() {
            Ok(value) => break value,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break None,
            Err(std::sync::mpsc::TryRecvError::Empty) => (),
        }
        match stream.read(&mut [0]) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) && start.elapsed() < Duration::from_secs(595) =>
            {
                continue;
            }
            _ => {
                cancel.stop();
                return Err(io::ErrorKind::Interrupted.into());
            }
        }
    };
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    Ok(target)
}
