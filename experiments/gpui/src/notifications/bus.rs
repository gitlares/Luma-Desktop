//! A single outstanding call crosses from the private session bus to the UI.
//! Only the panel mutates history. No polling thread or file-backed history.
use super::*;
use std::{
    collections::HashMap,
    future::poll_fn,
    sync::{Arc, Mutex},
    task::{Poll, Waker},
};
use zbus::{OwnedVariant, fdo, object_server::SignalEmitter};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

pub struct Slot<T>(Mutex<(Option<T>, Option<Waker>)>);
impl<T> Slot<T> {
    pub fn new() -> Arc<Self> {
        Arc::new(Self(Mutex::new((None, None))))
    }
    pub fn send(&self, value: T) -> fdo::Result<()> {
        let mut slot = self.0.lock().unwrap();
        if slot.0.is_some() {
            return Err(fdo::Error::LimitsExceeded("Request pending".into()));
        }
        slot.0 = Some(value);
        let wake = slot.1.take();
        drop(slot);
        if let Some(w) = wake {
            w.wake()
        }
        Ok(())
    }
    pub async fn take(&self) -> T {
        poll_fn(|cx| {
            let mut slot = self.0.lock().unwrap();
            if let Some(v) = slot.0.take() {
                Poll::Ready(v)
            } else {
                slot.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        })
        .await
    }
}

struct Incoming {
    app: String,
    title: String,
    body: String,
    timeout: i32,
}
struct Request {
    id: u32,
    post: Option<Incoming>,
    reply: Arc<Slot<fdo::Result<u32>>>,
}
struct Server(Arc<Slot<Request>>);
impl Server {
    async fn request(&self, id: u32, post: Option<Incoming>) -> fdo::Result<u32> {
        let reply = Slot::new();
        self.0.send(Request {
            id,
            post,
            reply: reply.clone(),
        })?;
        reply.take().await
    }
}
fn plain(s: &str, n: usize) -> String {
    s.chars()
        .take(n)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<&str> {
        vec!["body"]
    }
    fn get_server_information(&self) -> (&str, &str, &str, &str) {
        ("Luma", "Luma Desktop", env!("CARGO_PKG_VERSION"), "1.3")
    }
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        body: &str,
        _actions: Vec<String>,
        _hints: HashMap<String, OwnedVariant>,
        expire_timeout: i32,
    ) -> fdo::Result<u32> {
        self.request(
            replaces_id,
            Some(Incoming {
                app: plain(app_name, 64),
                title: plain(summary, 128),
                body: plain(body, 512),
                timeout: expire_timeout,
            }),
        )
        .await
    }
    async fn close_notification(&self, id: u32) -> fdo::Result<()> {
        self.request(id, None).await.map(|_| ())
    }
    #[zbus(signal)]
    async fn notification_closed(
        emitter: &SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;
}

pub(super) struct Origin {
    emitter: SignalEmitter<'static>,
    executor: BackgroundExecutor,
    _deadline: Option<Task<()>>,
}
impl Origin {
    pub(super) fn closed(self, id: u32, reason: u32) {
        let emitter = self.emitter;
        self.executor
            .spawn(async move {
                let _ = Server::notification_closed(&emitter, id, reason).await;
            })
            .detach();
    }
}

fn apply(
    d: &mut Desk,
    cx: &mut Context<Desk>,
    emitter: &SignalEmitter<'static>,
    id: u32,
    post: Option<Incoming>,
) -> fdo::Result<u32> {
    let center = &mut d.center;
    let existing = center
        .entries
        .iter()
        .position(|n| n.id == id && n.origin.is_some());
    if id != 0 && existing.is_none() {
        return Err(fdo::Error::InvalidArgs("Unknown notification".into()));
    }
    let Some(data) = post else {
        if id == 0 {
            return Err(fdo::Error::InvalidArgs("Invalid notification".into()));
        }
        center.close(id, 3);
        cx.notify();
        return Ok(id);
    };
    if let Some(index) = existing {
        center.entries.remove(index);
    }
    let id = if id == 0 { center.allocate() } else { id };
    let deadline = (data.timeout > 0).then(|| {
        let delay = cx
            .background_executor()
            .timer(Duration::from_millis(data.timeout as u64));
        cx.spawn(async move |desk, cx| {
            delay.await;
            let _ = desk.update(cx, |d, cx| {
                d.center.close(id, 1);
                cx.notify();
            });
        })
    });
    let mut notice = Notice::new(id, data.app, data.title);
    notice.body = data.body;
    notice.origin = Some(Origin {
        emitter: emitter.clone(),
        executor: cx.background_executor().clone(),
        _deadline: deadline,
    });
    center.insert(notice, d.menu == Some(MENU));
    cx.notify();
    Ok(id)
}

pub fn start(cx: &mut Context<Desk>) {
    if std::env::var("LUMA_PRIVATE_BUS").as_deref() != Ok("1") {
        return;
    }
    let inbox = Slot::new();
    let service = Server(inbox.clone());
    let connected = cx.background_executor().spawn(async move {
        zbus::block_on(
            zbus::connection::Builder::session()
                .serve_calls_sequentially(true)
                .replace_existing_names(false)
                .serve_at(PATH, service)
                .name(NAME)
                .build(),
        )
    });
    cx.spawn(async move |desk, cx| {
        let conn = match connected.await {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Luma: external notifications unavailable: {e}");
                return;
            }
        };
        let emitter = SignalEmitter::new(&conn, PATH).expect("static D-Bus path");
        loop {
            let Request { id, post, reply } = inbox.take().await;
            let result = desk
                .update(cx, |d, cx| apply(d, cx, &emitter, id, post))
                .unwrap_or_else(|_| Err(fdo::Error::Failed("Panel closed".into())));
            let _ = reply.send(result);
        }
    })
    .detach();
}

#[::core::prelude::v1::test]
fn bounded_text_and_backpressure() {
    assert_eq!(plain("A\nñ🎵z", 4), "A ñ🎵");
    let slot = Slot::new();
    slot.send(1).unwrap();
    assert!(slot.send(2).is_err());
    assert_eq!(zbus::block_on(slot.take()), 1);
}
