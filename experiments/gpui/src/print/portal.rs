//! XDG implementation interface. Only the session's portal may open dialogs.
//! Tokens carry the approval server-side, never a caller-provided output URI.
use super::*;
use std::{collections::HashMap, fs::File, os::fd::OwnedFd, sync::Mutex, time::Instant};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Str, fdo, message::Header};
type Dict = HashMap<String, OwnedVariant>;
type Response = (u32, Dict);
const PATH: &str = "/org/freedesktop/portal/desktop";
const BUS: &str = "org.freedesktop.impl.portal.desktop.luma";
const FRONT: &str = "org.freedesktop.portal.Desktop";

struct Prepared {
    owner: String,
    when: Instant,
    target: Target,
}
struct Server {
    inbox: Inbox,
    executor: BackgroundExecutor,
    tokens: Mutex<HashMap<u32, Prepared>>,
}
struct Request {
    sender: String,
    cancel: Arc<Cancel>,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    fn close(&self, #[zbus(header)] hdr: Header<'_>) -> fdo::Result<()> {
        if hdr.sender().is_none_or(|s| s.as_str() != self.sender) {
            return Err(fdo::Error::AccessDenied("Invalid sender".into()));
        }
        self.cancel.stop();
        Ok(())
    }
}

async fn begin(
    conn: &Connection,
    hdr: &Header<'_>,
    handle: &str,
    app: &str,
) -> fdo::Result<(String, Arc<Cancel>)> {
    let sender = hdr
        .sender()
        .ok_or_else(|| fdo::Error::AccessDenied("Missing sender".into()))?
        .to_string();
    let owner = fdo::DBusProxy::new(conn)
        .await?
        .get_name_owner(FRONT.try_into().unwrap())
        .await?;
    let parts: Vec<_> = handle.split('/').collect();
    if owner.as_str() != sender
        || !handle.starts_with("/org/freedesktop/portal/desktop/request/")
        || parts.len() != 8
    {
        return Err(fdo::Error::AccessDenied("Invalid request".into()));
    }
    let key = format!("{sender}:{}:{app}", parts[6]);
    let cancel = Cancel::new();
    if conn
        .object_server()
        .at(
            handle,
            Request {
                sender,
                cancel: cancel.clone(),
            },
        )
        .await?
        .is_some()
    {
        return Err(fdo::Error::Failed("Duplicate request".into()));
    }
    Ok((key, cancel))
}

fn permits_pdf(options: &mut Dict) -> bool {
    options
        .remove("supported_output_file_formats")
        .is_none_or(|value| {
            Vec::<String>::try_from(value).is_ok_and(|items| items.iter().any(|s| s == "pdf"))
        })
}
fn configure(options: &Options, settings: &mut Dict, setup: &mut Dict) {
    if let Some(r) = options.ranges(true).filter(|r| !r.is_empty()) {
        settings.insert("print-pages".into(), Str::from("ranges").into());
        settings.insert("page-ranges".into(), Str::from(r).into());
    }
    if options.paper != 0 {
        let (paper, width, height) = options::MEDIA[options.paper];
        setup.remove("Name");
        for key in ["PPDName", "DisplayName"] {
            setup.insert(key.into(), Str::from(paper).into());
        }
        setup.insert("Width".into(), width.into());
        setup.insert("Height".into(), height.into());
    }
    if options.orientation != 0 {
        let value = if options.orientation == 1 {
            "portrait"
        } else {
            "landscape"
        };
        setup.insert("Orientation".into(), Str::from(value).into());
    }
    if options.scale != 0 {
        settings.insert(
            "scale".into(),
            Str::from(options::SCALE[options.scale].to_string()).into(),
        );
    }
}
pub(super) fn printers() -> Vec<String> {
    let Ok(out) = Command::new("/usr/bin/lpstat")
        .args(["-a"])
        .env("LC_ALL", "C")
        .output()
    else {
        return vec![];
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|line| line.contains(" accepting requests") && !line.contains(" not accepting"))
        .filter_map(|s| s.split_whitespace().next())
        .filter(|s| !s.eq_ignore_ascii_case("Luma-PDF") && !s.starts_with('-'))
        .take(64)
        .map(String::from)
        .collect()
}
fn deliver(target: Target, fd: zbus::OwnedFd, cancel: &Cancel) -> io::Result<()> {
    deliver_file(target, File::from(OwnedFd::from(fd)), cancel)
}
pub(super) fn deliver_file(target: Target, mut file: File, cancel: &Cancel) -> io::Result<()> {
    let m = file.metadata()?;
    if !m.is_file() || !(6..=MAX_JOB).contains(&m.len()) || cancel.stopped() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    use std::io::Seek;
    file.rewind()?;
    match target {
        Target::Review(..) => Err(io::ErrorKind::PermissionDenied.into()),
        Target::Pdf(dest, _) => dest.save(file, m.len(), true, || cancel.stopped()),
        Target::Printer(name, options) => {
            let mut header = [0; 5];
            file.read_exact(&mut header)?;
            if &header != b"%PDF-" {
                return Err(io::ErrorKind::InvalidData.into());
            }
            file.rewind()?;
            if !cancel.stopped()
                && Command::new("/usr/bin/lp")
                    .args(["-s", "-d", &name])
                    .args(options.lp_args())
                    .stdin(file)
                    .status()?
                    .success()
            {
                Ok(())
            } else {
                Err(io::ErrorKind::Other.into())
            }
        }
    }
}

impl Server {
    async fn ask(
        &self,
        name: String,
        cancel: Arc<Cancel>,
        preview: Preview,
        parent: String,
    ) -> Option<Target> {
        let list = self.executor.spawn(async { printers() }).await;
        if cancel.stopped() {
            return None;
        }
        choose(
            &self.inbox,
            luma_pdf::delivery::title(&name),
            list,
            cancel,
            preview,
            parent,
        )
        .await
    }
    fn prepare(
        &self,
        owner: String,
        target: Target,
        mut settings: Dict,
        mut setup: Dict,
    ) -> io::Result<Dict> {
        let mut tokens = self.tokens.lock().unwrap();
        tokens.retain(|_, t| t.when.elapsed() < Duration::from_secs(300));
        if tokens.len() >= 64 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut buf = [0; 4];
        File::open("/dev/urandom")?.read_exact(&mut buf)?;
        let token = u32::from_ne_bytes(buf);
        if token == 0 || tokens.contains_key(&token) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let printer = match &target {
            Target::Pdf(_, options) | Target::Review(_, _, options) => {
                configure(options, &mut settings, &mut setup);
                "Luma-PDF"
            }
            Target::Printer(name, _) => name.as_str(),
        };
        settings.remove("output-uri");
        settings.insert("printer".into(), Str::from(printer).into());
        settings.insert("output-file-format".into(), Str::from("pdf").into());
        tokens.insert(
            token,
            Prepared {
                owner,
                when: Instant::now(),
                target,
            },
        );
        Ok(Dict::from([
            ("settings".into(), settings.into()),
            ("page-setup".into(), setup.into()),
            ("token".into(), token.into()),
        ]))
    }
    fn consume(&self, owner: &str, token: u32) -> Option<Target> {
        take_token(&mut self.tokens.lock().unwrap(), owner, token)
    }
}
fn take_token(tokens: &mut HashMap<u32, Prepared>, owner: &str, token: u32) -> Option<Target> {
    if tokens.get(&token)?.owner != owner {
        return None;
    }
    tokens
        .remove(&token)
        .filter(|p| p.when.elapsed() < Duration::from_secs(300))
        .map(|p| p.target)
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Print")]
impl Server {
    #[zbus(property)]
    fn version(&self) -> u32 {
        1
    }
    #[allow(clippy::too_many_arguments)]
    #[zbus(out_args("response", "results"))]
    async fn prepare_print(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        settings: Dict,
        page_setup: Dict,
        mut options: Dict,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] hdr: Header<'_>,
    ) -> fdo::Result<(u32, Dict)> {
        let (owner, cancel) = begin(conn, &hdr, &handle, &app_id).await?;
        let result: Response = if !permits_pdf(&mut options) {
            (2, Dict::new())
        } else {
            let name = settings
                .get("output-basename")
                .and_then(|s| <&str>::try_from(s).ok())
                .map(String::from)
                .unwrap_or(title);
            let orientation = match page_setup
                .get("Orientation")
                .and_then(|v| <&str>::try_from(v).ok())
            {
                Some("portrait") => 1,
                Some("landscape") => 2,
                _ => 0,
            };
            match self
                .ask(
                    name,
                    cancel.clone(),
                    Preview::Prepare(orientation),
                    parent_window,
                )
                .await
            {
                Some(target) if !cancel.stopped() => self
                    .prepare(owner, target, settings, page_setup)
                    .map(|data| (0, data))
                    .unwrap_or((2, Dict::new())),
                _ => (1, Dict::new()),
            }
        };
        let _ = conn
            .object_server()
            .remove::<Request, _>(handle.as_str())
            .await;
        Ok(result)
    }
    #[allow(clippy::too_many_arguments)]
    #[zbus(out_args("response", "results"))]
    async fn print(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        fd: zbus::OwnedFd,
        mut options: Dict,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] hdr: Header<'_>,
    ) -> fdo::Result<(u32, Dict)> {
        let (owner, cancel) = begin(conn, &hdr, &handle, &app_id).await?;
        let ticket = options.remove("token");
        let prepared = ticket.is_some();
        let allowed = permits_pdf(&mut options);
        let saved = ticket
            .and_then(|t| u32::try_from(t).ok())
            .and_then(|t| self.consume(&owner, t));
        let invalid = !allowed || (prepared && saved.is_none());
        let target = if invalid {
            None
        } else {
            match saved {
                Some(t @ (Target::Pdf(..) | Target::Printer(..))) => Some(t),
                draft => {
                    let (folder, parent_window) = match draft {
                        Some(Target::Review(path, parent, _)) => (Some(path), parent),
                        _ => (None, parent_window),
                    };
                    let preview = std::os::fd::AsFd::as_fd(&fd)
                        .try_clone_to_owned()
                        .ok()
                        .map(File::from)
                        .filter(|f| {
                            f.metadata()
                                .is_ok_and(|m| m.is_file() && (6..=MAX_JOB).contains(&m.len()))
                        });
                    match preview {
                        Some(file) => {
                            self.ask(
                                title,
                                cancel.clone(),
                                Preview::Ready(Arc::new(file), folder),
                                parent_window,
                            )
                            .await
                        }
                        None => {
                            let _ = conn
                                .object_server()
                                .remove::<Request, _>(handle.as_str())
                                .await;
                            return Ok((2, Dict::new()));
                        }
                    }
                }
            }
        };
        let response = match target {
            Some(target) => {
                if self
                    .executor
                    .spawn(async move { deliver(target, fd, &cancel) })
                    .await
                    .is_ok()
                {
                    0
                } else {
                    2
                }
            }
            None if invalid => 2,
            None => 1,
        };
        let _ = conn
            .object_server()
            .remove::<Request, _>(handle.as_str())
            .await;
        Ok((response, Dict::new()))
    }
}
pub(super) fn start(inbox: Inbox, cx: &mut Context<Desk>) {
    let server = Server {
        inbox,
        executor: cx.background_executor().clone(),
        tokens: Default::default(),
    };
    let job = cx.background_executor().spawn(async move {
        zbus::block_on(async move {
            zbus::connection::Builder::session()
                .serve_at(PATH, server)
                .name(BUS)
                .build()
                .await
        })
    });
    cx.spawn(async move |desk, cx| match job.await {
        Ok(conn) => {
            let _ = desk.update(cx, |_, cx| cx.on_release(move |_, _| drop(conn)).detach());
        }
        Err(e) => eprintln!("Luma PDF portal: {e}"),
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn gtk_layout_request() {
        let options = Options {
            paper: 1,
            orientation: 2,
            pages: "2, 5-7".into(),
            scale: 1,
            ..Default::default()
        };
        let (mut settings, mut setup) = (Dict::new(), Dict::new());
        configure(&options, &mut settings, &mut setup);
        for (dict, key, value) in [
            (&settings, "print-pages", "ranges"),
            (&settings, "page-ranges", "1,4-6"),
            (&settings, "scale", "75"),
            (&setup, "Orientation", "landscape"),
            (&setup, "PPDName", "A4"),
        ] {
            assert_eq!(<&str>::try_from(&dict[key]).unwrap(), value);
        }
    }
    #[::core::prelude::v1::test]
    fn approval_is_private_single_use_and_expires() {
        let mut tokens = HashMap::new();
        for (key, age) in [(5, 0), (6, 301)] {
            tokens.insert(
                key,
                Prepared {
                    owner: "first".into(),
                    when: Instant::now() - Duration::from_secs(age),
                    target: Target::Printer("office".into(), Options::default()),
                },
            );
        }
        assert!(take_token(&mut tokens, "other", 5).is_none());
        assert!(take_token(&mut tokens, "first", 5).is_some());
        assert!(take_token(&mut tokens, "first", 5).is_none());
        assert!(take_token(&mut tokens, "first", 6).is_none());
    }
}
