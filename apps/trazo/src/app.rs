//! The GPUI window list owns the document registry. Never retain a closed view.
use super::*;
pub(super) struct Session {
    pub labels: Labels,
    pub quitting: bool,
    loading: usize,
}
impl Global for Session {}
type Handle = WindowHandle<TrazoWindow>;
fn windows(cx: &App) -> Vec<Handle> {
    cx.windows()
        .into_iter()
        .filter_map(|h| h.downcast())
        .collect()
}
fn finish(cx: &mut App) {
    if cx.global::<Session>().loading == 0 && cx.windows().is_empty() {
        cx.quit()
    }
}
pub fn cancel(cx: &mut App) {
    cx.global_mut::<Session>().quitting = false;
    cx.defer(|cx| {
        for h in windows(cx) {
            let _ = h.update(cx, |s, _, cx| {
                s.closing = false;
                s.approved = None;
                cx.notify()
            });
        }
    });
}
pub fn review(cx: &mut App) {
    cx.global_mut::<Session>().quitting = true;
    for h in windows(cx) {
        let pending = h
            .update(cx, |s, w, cx| {
                if s.saving {
                    return true;
                }
                if s.awaiting.is_none()
                    && s.dirty(cx)
                    && s.approved.as_ref() != Some(s.editor.read(cx).editor().document().root())
                {
                    s.field = None;
                    s.search = None;
                    s.closing = true;
                    w.activate_window();
                    cx.notify();
                    return true;
                }
                false
            })
            .unwrap_or(false);
        if pending {
            return;
        }
    }
    for h in windows(cx) {
        let _ = h.update(cx, |s, w, cx| {
            if s.awaiting.is_some() {
                w.remove_window()
            } else {
                s.checkpoint(Some(Discard), cx)
            }
        });
    }
}
pub fn open(path: Option<PathBuf>, cx: &mut App) {
    if cx.global::<Session>().quitting {
        cancel(cx)
    }
    let Some(path) = path else {
        return window(File::default(), None, None, None, cx);
    };
    cx.global_mut::<Session>().loading += 1;
    let job = cx
        .background_executor()
        .spawn(async move { File::open(path) });
    cx.spawn(async move |cx| {
        let result = job.await;
        cx.update(move |cx| {
            cx.global_mut::<Session>().loading -= 1;
            match result {
                Ok((file, source)) => {
                    for h in windows(cx) {
                        if h.read(cx).is_ok_and(|v| v.file.path == file.path) {
                            let _ = h.update(cx, |_, w, _| w.activate_window());
                            return;
                        }
                    }
                    window(file, Some(source), None, None, cx)
                }
                Err(e) => window(File::default(), None, Some(e), None, cx),
            }
            finish(cx);
        });
    })
    .detach()
}
fn dispatch(args: luma_app::Request, cx: &mut App) {
    if args.is_empty() {
        if let Some(h) = windows(cx).first() {
            let _ = h.update(cx, |_, w, _| w.activate_window());
        } else {
            open(None, cx)
        }
    }
    for arg in args {
        open((arg != "--new").then(|| arg.into()), cx)
    }
}
pub fn run(labels: Labels) -> std::io::Result<()> {
    let mut args = luma_app::paths(std::env::args_os().skip(1))?;
    let Some(owner) = luma_app::activate("org.luma.Trazo", &args)? else {
        return Ok(());
    };
    let mut drafts = Vec::new();
    if args.is_empty()
        && let Some(dir) = recovery::directory()
    {
        let cfg = config();
        while drafts.len() < 20
            && let Some(item) = Draft::latest(&dir, &cfg)
        {
            drafts.push(item);
        }
    }
    // Linux GPUI checks for at least one window when its startup callback returns.
    // Load one file before starting the event loop, then dispatch the rest asynchronously.
    let first = if !args.is_empty() && args[0] != "--new" {
        Some(File::open(args.remove(0).into()))
    } else {
        None
    };
    gpui_platform::application().run(move |cx| {
        cx.set_quit_mode(QuitMode::Explicit);
        cx.set_global(Session {
            labels,
            quitting: false,
            loading: 0,
        });
        cx.on_window_closed(|cx, _| cx.defer(finish)).detach();
        owner.listen(cx, dispatch);
        if let Some(first) = first {
            match first {
                Ok((file, data)) => window(file, Some(data), None, None, cx),
                Err(e) => window(File::default(), None, Some(e), None, cx),
            }
            if !args.is_empty() {
                dispatch(args, cx)
            }
        } else if drafts.is_empty() {
            dispatch(args, cx)
        } else {
            for (draft, data) in drafts {
                window(File::default(), Some(data), None, Some(draft), cx)
            }
        }
        cx.activate(true);
    });
    Ok(())
}
