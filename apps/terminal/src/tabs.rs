use super::*;
use std::{
    future::poll_fn,
    io::Read,
    sync::{
        Arc, Mutex, Weak,
        mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    },
    task::{Poll, Waker},
    thread,
};

pub struct Tab {
    pub id: usize,
    pub session: Session,
    pub grid: grid::Grid,
    pub profile: Profile,
}
type Event = (usize, Vec<u8>);
type Signal = Mutex<Option<Waker>>;
#[derive(Clone)]
pub struct Output {
    sender: SyncSender<Event>,
    signal: Arc<Signal>,
}
pub struct Input {
    receiver: Receiver<Event>,
    signal: Weak<Signal>,
}
impl Output {
    fn send(&self, event: Event) -> bool {
        if self.sender.send(event).is_err() {
            return false;
        }
        let waiting = self.signal.lock().unwrap().take();
        if let Some(w) = waiting {
            w.wake();
        }
        true
    }
}
impl Input {
    async fn next(&self) -> Option<Event> {
        poll_fn(|cx| {
            let Some(signal) = self.signal.upgrade() else {
                return Poll::Ready(None);
            };
            // Check and register under one lock, so a concurrent send cannot
            // miss the wakeup. Never hold this lock during a blocking send.
            let mut waiting = signal.lock().unwrap();
            match self.receiver.try_recv() {
                Ok(event) => Poll::Ready(Some(event)),
                Err(TryRecvError::Disconnected) => Poll::Ready(None),
                Err(TryRecvError::Empty) => {
                    *waiting = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await
    }
}

impl Tab {
    pub fn open(
        id: usize,
        profile: Profile,
        size: wezterm_term::TerminalSize,
        tx: Output,
        argv: Vec<std::ffi::OsString>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (mut session, mut reader) = Session::open(size, argv)?;
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        let watch = session
            .exit_watch()
            .map_err(|e| {
                eprintln!("Terminal: shell exit notification unavailable, using PTY EOF ({e})");
            })
            .ok();
        session.term.set_config(std::sync::Arc::new(profile));
        // Blocking PTY reads must not occupy a GPUI worker per background tab.
        thread::Builder::new()
            .name(format!("pty-{id}"))
            .spawn(move || {
                let mut bytes = [0; 16384];
                loop {
                    #[cfg(all(target_os = "linux", target_env = "gnu"))]
                    if watch.as_ref().is_some_and(|w| !w.readable()) {
                        tx.send((id, Vec::new()));
                        break;
                    }
                    let n = match reader.read(&mut bytes) {
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Ok(n) => n,
                        Err(_) => 0,
                    };
                    if !tx.send((id, bytes[..n].to_vec())) || n == 0 {
                        break;
                    }
                }
            })?;
        Ok(Self {
            id,
            session,
            grid: Default::default(),
            profile,
        })
    }
}
pub fn channel() -> (Output, Input) {
    let (sender, receiver) = sync_channel(8);
    let signal = Arc::new(Mutex::new(None));
    (
        Output {
            sender,
            signal: signal.clone(),
        },
        Input {
            receiver,
            signal: Arc::downgrade(&signal),
        },
    )
}
impl View {
    pub fn listen(rx: Input, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut batch = 0;
            while let Some((id, bytes)) = rx.next().await {
                // Hand control back after a full queue, even under sustained output.
                if batch == 8 {
                    cx.background_executor().spawn(async {}).await;
                    batch = 0;
                }
                batch += 1;
                if this
                    .update(cx, |v, cx| {
                        let Some(i) = v.tabs.iter().position(|tab| tab.id == id) else {
                            return;
                        };
                        if bytes.is_empty() {
                            v.remove(i, cx);
                            return;
                        }
                        let tab = &mut v.tabs[i];
                        tab.grid.advance(&mut tab.session.term, &bytes);
                        if v.active == i {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    pub fn remove(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.tabs.len() == 1 {
            self.close_window(cx);
            return;
        }
        self.tabs.remove(i);
        if self.active > i || self.active == self.tabs.len() {
            self.active -= 1;
        }
        self.overlay = None;
        cx.notify();
    }
    pub fn new_tab(&mut self, w: &Window, cx: &mut Context<Self>) {
        let size = w.viewport_size();
        let id = self.next;
        match Tab::open(
            id,
            self.default,
            geometry(size.width.into(), f32::from(size.height) - BAR),
            self.tx.clone(),
            Vec::new(),
        ) {
            Ok(tab) => {
                self.next += 1;
                self.tabs.push(tab);
                self.active = self.tabs.len() - 1;
                self.overlay = None;
                cx.notify();
            }
            Err(e) => {
                eprintln!("Terminal: {e}");
                self.overlay = Some(Overlay::Error);
                cx.notify();
            }
        }
    }
}

#[test]
fn queue_preserves_source_and_end_marker() {
    use std::{
        future::Future,
        sync::atomic::{AtomicBool, Ordering},
        task::{Context, Wake},
    };
    #[derive(Default)]
    struct Notice(AtomicBool);
    impl Wake for Notice {
        fn wake(self: Arc<Self>) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let notice = Arc::new(Notice::default());
    let waker = Waker::from(notice.clone());
    let mut cx = Context::from_waker(&waker);
    let (tx, rx) = channel();
    let mut pending = std::pin::pin!(rx.next());
    assert!(pending.as_mut().poll(&mut cx).is_pending());
    assert!(tx.send((7, vec![1])));
    assert!(notice.0.load(Ordering::Relaxed));
    assert!(tx.send((8, vec![])));
    assert_eq!(
        pending.as_mut().poll(&mut cx),
        Poll::Ready(Some((7, vec![1])))
    );
    assert_eq!(
        std::pin::pin!(rx.next()).poll(&mut cx),
        Poll::Ready(Some((8, vec![])))
    );
}
