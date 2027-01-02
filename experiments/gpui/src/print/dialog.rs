//! One save surface for CUPS and XDG. Never expose the chosen path to the caller.
use super::*;
use luma_ui::{WindowAction, lights, name_field::Field};
use std::path::Path;

type Entry = (String, bool);
fn entries(path: &Path) -> io::Result<Vec<Entry>> {
    let mut list = vec![];
    for e in fs::read_dir(path)?.flatten() {
        let Ok(name) = e.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') || name.chars().any(char::is_control) {
            continue;
        }
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir()
            || (t.is_file()
                && e.path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("pdf")))
        {
            list.push((name, t.is_dir()))
        }
    }
    list.sort_by_cached_key(|(name, dir)| (!dir, name.to_lowercase()));
    Ok(list)
}
fn leaf(text: &str, pdf: bool) -> Option<String> {
    let name = text.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.contains('/')
        || name.chars().any(char::is_control)
    {
        return None;
    }
    let mut name = name.to_owned();
    if pdf && !name.to_ascii_lowercase().ends_with(".pdf") {
        name.push_str(".pdf")
    }
    (name.len() <= 255).then_some(name)
}

struct Dialog {
    viewer: Option<Entity<luma_pdf::Viewer>>,
    prefs: settings::Preferences,
    focus: FocusHandle,
    prompt: Prompt,
    done: bool,
    _closing: Task<()>,
    name: Field,
    folder: PathBuf,
    places: Vec<(String, PathBuf)>,
    menu: Option<usize>,
    items: Vec<Entry>,
    cursor: Option<usize>,
    scroll: UniformListScrollHandle,
    loading: bool,
    error: bool,
    creating: Option<Field>,
    confirm: Option<Destination>,
    printer: usize,
}
impl Drop for Dialog {
    fn drop(&mut self) {
        if !self.done {
            (self.prompt.reply)(None);
        }
    }
}
pub(super) fn open(prompt: Prompt, cx: &mut App) -> bool {
    if prompt.cancel.stopped() {
        return false;
    }
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return false;
    };
    let opts = WindowOptions {
        app_id: Some("org.luma.PDF".into()),
        titlebar: None,
        is_resizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(
                px(surfaces::PDF_DIALOG.0 as f32),
                px(surfaces::PDF_DIALOG.1 as f32),
            ),
            cx,
        ))),
        ..Default::default()
    };
    let reply = prompt.reply.clone();
    let job = cx.open_window(opts, move |w, cx| {
        w.set_window_title(&ui().pdf.title);
        cx.new(move |cx: &mut Context<Dialog>| {
            let focus = cx.focus_handle();
            w.focus(&focus, cx);
            let stop = prompt.cancel.signal.clone();
            let closing = cx.spawn_in(w, async move |this, cx| {
                stop.take().await;
                let _ = this.update_in(cx, |_, w, _| w.remove_window());
            });
            let name = if prompt.name.is_empty() {
                &ui().pdf.untitled
            } else {
                &prompt.name
            };
            let mut folder = home.clone();
            let mut filename = format!("{name}.pdf");
            let mut review = false;
            if let Preview::Ready(_, Some(path)) = &prompt.preview {
                if let (Some(dir), Some(leaf)) = (path.parent(), path.file_name()) {
                    folder = dir.to_owned();
                    filename = leaf.to_string_lossy().into_owned();
                    review = true;
                }
            }
            let mut view = Dialog {
                viewer: None,
                prefs: settings::Preferences::load(),
                focus,
                name: Field::naming(filename, false),
                folder: home.clone(),
                places: vec![(ui().home.clone(), home.clone())],
                menu: None,
                prompt,
                done: false,
                _closing: closing,
                items: vec![],
                cursor: None,
                scroll: Default::default(),
                loading: false,
                error: false,
                creating: None,
                confirm: None,
                printer: 0,
            };
            let start = home.clone();
            cx.spawn(async move |this, cx| {
                let places = cx
                    .background_executor()
                    .spawn(async move {
                        let config = std::env::var_os("XDG_CONFIG_HOME")
                            .map(PathBuf::from)
                            .filter(|p| p.is_absolute())
                            .unwrap_or_else(|| start.join(".config"));
                        crate::places::user_folders(&start, &config)
                    })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    for (key, path) in places {
                        let label = match key {
                            "DESKTOP" => &ui().files.desktop,
                            "DOCUMENTS" => &ui().files.documents,
                            "DOWNLOAD" => &ui().files.downloads,
                            _ => continue,
                        };
                        s.places.push((label.clone(), path));
                    }
                    cx.notify()
                });
            })
            .detach();
            view.browse(folder, false, cx);
            if review {
                view.review(w, cx)
            }
            view
        })
    });
    cx.spawn(async move |_| {
        if job.await.is_err() {
            reply(None);
        }
    })
    .detach();
    true
}
impl Dialog {
    fn browse(&mut self, path: PathBuf, create: bool, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error = false;
        let job = cx.background_executor().spawn(async move {
            if create {
                fs::create_dir(&path)?;
            }
            let list = entries(&path)?;
            Ok::<_, io::Error>((path, list))
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |s, cx| {
                s.loading = false;
                if let Ok((path, items)) = result {
                    s.folder = path;
                    s.items = items;
                    s.creating = None;
                    s.cursor = None;
                    s.scroll = Default::default();
                } else {
                    s.error = true
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify()
    }
    fn pick(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some((name, dir)) = self.items.get(i) {
            if *dir {
                self.browse(self.folder.join(name), false, cx)
            } else {
                self.name = Field::naming(name.clone(), false);
                self.cursor = None;
                cx.notify()
            }
        }
    }
    fn finish(&mut self, target: Option<Target>, w: &mut Window) {
        if !self.done {
            self.done = true;
            (self.prompt.reply)(target);
        }
        w.remove_window()
    }
    fn review(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        match &self.prompt.preview {
            Preview::Unavailable => (),
            Preview::Prepare => {
                if let Some(name) = leaf(&self.name.text, true) {
                    self.finish(Some(Target::Review(self.folder.join(name))), w);
                } else {
                    self.error = true;
                    cx.notify()
                }
            }
            Preview::Ready(file, _) => {
                self.viewer = Some(luma_pdf::Viewer::open_file(
                    file.clone(),
                    (548., 284.),
                    crate::locale::language(),
                    cx,
                ));
                cx.notify()
            }
        }
    }
    fn accept(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.loading || self.prompt.cancel.stopped() {
            return;
        }
        if let Some(i) = self.menu.take() {
            self.printer = i;
            cx.notify();
            return;
        }
        if let Some(dest) = self.confirm.take() {
            self.finish(Some(Target::Pdf(dest)), w);
            return;
        }
        if self.printer > 0 {
            self.finish(
                Some(Target::Printer(
                    self.prompt.printers[self.printer - 1].clone(),
                )),
                w,
            );
            return;
        }
        if let Some(f) = &self.creating {
            if let Some(name) = leaf(&f.text, false) {
                self.browse(self.folder.join(name), true, cx)
            } else {
                self.error = true;
                cx.notify()
            }
            return;
        }
        if let Some(i) = self.cursor.take() {
            self.pick(i, cx);
            return;
        }
        let Some(name) = leaf(&self.name.text, true) else {
            self.error = true;
            cx.notify();
            return;
        };
        let path = self.folder.join(name);
        self.loading = true;
        cx.notify();
        let job = cx
            .background_executor()
            .spawn(async move { Destination::inspect(path) });
        cx.spawn_in(w, async move |this, cx| {
            let result = job.await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.loading = false;
                match result {
                    Ok(dest) if dest.exists() => s.confirm = Some(dest),
                    Ok(dest) => s.finish(Some(Target::Pdf(dest)), w),
                    Err(_) => s.error = true,
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn back(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.viewer.take().is_none()
            && self.menu.take().is_none()
            && self.confirm.take().is_none()
            && self.creating.take().is_none()
        {
            self.finish(None, w)
        }
        self.error = false;
        cx.notify()
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        cx.stop_propagation();
        w.prevent_default();
        if let Some(viewer) = &self.viewer {
            match k.key.as_str() {
                "escape" | "enter" => self.back(w, cx),
                "w" if k.modifiers.platform => self.finish(None, w),
                _ => {
                    viewer.update(cx, |v, cx| v.key(k, cx));
                }
            }
            return;
        }
        match k.key.as_str() {
            "escape" => self.back(w, cx),
            "w" if k.modifiers.platform => self.finish(None, w),
            "enter" if !e.is_held => self.accept(w, cx),
            "down" | "up" if self.menu.is_some() => {
                let i = self.menu.unwrap();
                self.menu = Some(if k.key == "up" {
                    i.saturating_sub(1)
                } else {
                    (i + 1).min(self.prompt.printers.len())
                });
            }
            _ if self.menu.is_some() => return,
            "p" if k.modifiers.platform
                && !self.prompt.printers.is_empty()
                && self.confirm.is_none()
                && self.creating.is_none() =>
            {
                self.menu = Some(self.printer)
            }
            _ if self.confirm.is_some() || self.loading || self.printer != 0 => return,
            "n" if k.modifiers.platform && k.modifiers.shift => {
                self.creating = Some(Field::default())
            }
            "up" if k.modifiers.platform && self.creating.is_none() => {
                if let Some(parent) = self.folder.parent() {
                    self.browse(parent.to_owned(), false, cx)
                }
            }
            "down" | "up" if self.creating.is_none() && !self.items.is_empty() => {
                let i = if k.key == "down" {
                    self.cursor.map_or(0, |n| (n + 1).min(self.items.len() - 1))
                } else {
                    self.cursor
                        .map_or(self.items.len() - 1, |n| n.saturating_sub(1))
                };
                self.cursor = Some(i);
                self.scroll.scroll_to_item(i, ScrollStrategy::Center);
            }
            _ => {
                self.cursor = None;
                self.error = false;
                self.creating.as_mut().unwrap_or(&mut self.name).key(k, cx);
            }
        }
        cx.notify()
    }
}
impl Render for Dialog {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.prefs.colors(w);
        let t = &ui().pdf;
        let weak = cx.weak_entity();
        let button = |id: &'static str, label: &str, primary: bool| {
            row()
                .id(id)
                .justify_center()
                .h(px(29.))
                .min_w(px(74.))
                .px(px(13.))
                .rounded(px(8.))
                .cursor_pointer()
                .bg(if primary { c.accent } else { c.selection })
                .text_color(if primary { rgb(0xffffff) } else { c.ink })
                .hover(|s| s.opacity(0.85))
                .active(|s| s.opacity(0.7))
                .child(label.to_owned())
        };
        let field = self.creating.as_ref().unwrap_or(&self.name);
        let (left, selected, right) = field.parts();
        let input = row()
            .id("filename")
            .flex_1()
            .min_w_0()
            .h(px(31.))
            .rounded(px(7.))
            .bg(c.card)
            .px(px(8.))
            .overflow_hidden()
            .border_2()
            .border_color(c.accent)
            .child(left.to_string())
            .child(div().bg(c.selection).child(selected.to_string()))
            .when(selected.is_empty(), |d| {
                d.child(div().w(px(1.5)).h(px(16.)).bg(c.accent))
            })
            .child(right.to_string())
            .on_click(cx.listener(|s, _, _, cx| {
                let f = s.creating.as_mut().unwrap_or(&mut s.name);
                f.anchor = f.text.len();
                f.caret = f.anchor;
                s.cursor = None;
                cx.notify()
            }));
        let locked =
            self.creating.is_some() || self.confirm.is_some() || self.printer > 0 || self.loading;
        let mut side = div()
            .w(px(144.))
            .flex_none()
            .h_full()
            .bg(c.side)
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(3.));
        let folder_icon = move || {
            svg()
                .data(include_bytes!("../../../../assets/brand/folder-symbolic.svg").as_slice())
                .size(px(17.))
                .flex_none()
                .text_color(c.accent)
        };
        for (idx, (name, path)) in self.places.iter().cloned().enumerate() {
            side = side.child(
                row()
                    .id(("place", idx))
                    .rounded(px(6.))
                    .h(px(29.))
                    .px(px(8.))
                    .gap(px(6.))
                    .when(self.folder == path, |d| d.bg(c.selection))
                    .when(idx == 0, |d| d.child(div().text_color(c.accent).child("⌂")))
                    .when(idx != 0, |d| d.child(folder_icon()))
                    .child(name.clone())
                    .when(!locked, |d| {
                        d.cursor_pointer().hover(|d| d.bg(c.selection)).on_click(
                            cx.listener(move |s, _, _, cx| s.browse(path.clone(), false, cx)),
                        )
                    }),
            );
        }
        let count = self.items.len();
        let body = row()
            .mx(px(18.))
            .flex_1()
            .min_h(px(0.))
            .overflow_hidden()
            .bg(c.card)
            .border_1()
            .border_color(c.line)
            .rounded(px(9.))
            .child(side)
            .when(count == 0, |d| {
                d.child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_color(c.muted)
                        .child(if self.loading {
                            t.busy.clone()
                        } else {
                            t.empty.clone()
                        }),
                )
            })
            .when(count > 0, |d| {
                d.child(
                    uniform_list(
                        "pdf-folders",
                        count,
                        cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                            range
                                .map(|i| {
                                    let (name, folder) = &s.items[i];
                                    row()
                                        .id(("pdf-file", i))
                                        .h(px(29.))
                                        .w_full()
                                        .px(px(11.))
                                        .gap(px(6.))
                                        .when(s.cursor == Some(i), |d| d.bg(c.selection))
                                        .when(*folder, |d| d.child(folder_icon()))
                                        .when(!*folder, |d| {
                                            d.child(
                                                div()
                                                    .text_size(px(10.))
                                                    .text_color(c.muted)
                                                    .child("PDF"),
                                            )
                                        })
                                        .child(
                                            div().flex_1().min_w_0().truncate().child(name.clone()),
                                        )
                                        .when(!locked, |d| {
                                            d.cursor_pointer()
                                                .hover(|h| h.bg(c.selection))
                                                .on_click(
                                                    cx.listener(move |s, _, _, cx| s.pick(i, cx)),
                                                )
                                        })
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .h_full()
                    .min_w_0()
                    .flex_1(),
                )
            });
        let printer = if self.printer == 0 {
            "Luma PDF".to_owned()
        } else {
            self.prompt.printers[self.printer - 1].clone()
        };
        let heading = if self.prompt.printers.is_empty() {
            t.title.clone()
        } else {
            t.print.clone()
        };
        let titlebar = row()
            .h(px(49.))
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
            .child(lights(
                w,
                [&ui().close, &ui().minimize, &ui().zoom],
                move |a, w, cx| match a {
                    WindowAction::Close => {
                        let _ = weak.update(cx, |s, _| s.finish(None, w));
                    }
                    WindowAction::Hide => w.minimize_window(),
                    WindowAction::Full => (),
                },
            ))
            .child(strong().flex_1().text_center().child(heading))
            .child(div().w(px(85.)));
        let label = |text: &str| {
            div()
                .w(px(110.))
                .text_right()
                .text_color(c.muted)
                .child(text.to_owned())
        };
        let mut frame = base()
            .bg(c.paper)
            .rounded(px(14.))
            .overflow_hidden()
            .border_1()
            .border_color(c.line)
            .flex()
            .flex_col()
            .text_size(px(13.))
            .text_color(c.ink)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(titlebar);
        if let Some(viewer) = &self.viewer {
            return frame
                .child(
                    div()
                        .mx(px(18.))
                        .flex_1()
                        .min_h(px(0.))
                        .bg(c.side)
                        .rounded(px(8.))
                        .overflow_hidden()
                        .child(viewer.clone()),
                )
                .child(
                    row()
                        .px(px(18.))
                        .h(px(61.))
                        .flex_none()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(self.name.text.clone()),
                        )
                        .child(
                            button("return", &t.back, true)
                                .on_click(cx.listener(|s, _, w, cx| s.back(w, cx))),
                        ),
                );
        }
        if !self.prompt.printers.is_empty() && self.confirm.is_none() && self.creating.is_none() {
            frame = frame.child(
                row()
                    .mx(px(18.))
                    .mb(px(9.))
                    .gap(px(10.))
                    .child(label(&t.printer))
                    .child(
                        button("printer", &format!("{printer}   ▾"), false).on_click(cx.listener(
                            |s, _, _, cx| {
                                s.menu = if s.menu.is_none() {
                                    Some(s.printer)
                                } else {
                                    None
                                };
                                cx.notify()
                            },
                        )),
                    ),
            );
        }
        if let Some(chosen) = self.menu {
            let mut menu = div()
                .id("printer-list")
                .mx(px(18.))
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .rounded(px(8.))
                .bg(c.card)
                .p(px(6.));
            for (i, name) in std::iter::once("Luma PDF")
                .chain(self.prompt.printers.iter().map(String::as_str))
                .enumerate()
            {
                menu = menu.child(
                    row()
                        .id(("printer-option", i))
                        .h(px(30.))
                        .rounded(px(5.))
                        .px(px(10.))
                        .cursor_pointer()
                        .when(i == chosen, |d| d.bg(c.selection))
                        .hover(|d| d.bg(c.selection))
                        .child(name.to_owned())
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.printer = i;
                            s.menu = None;
                            cx.notify()
                        })),
                );
            }
            return frame
                .child(menu)
                .child(
                    row().justify_end().px(px(18.)).h(px(61.)).child(
                        button("back", &t.cancel, false)
                            .on_click(cx.listener(|s, _, w, cx| s.back(w, cx))),
                    ),
                );
        }
        if let Some(dest) = &self.confirm {
            frame = frame.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .px(px(50.))
                    .gap(px(14.))
                    .child(strong().text_size(px(17.)).child(t.confirm.clone()))
                    .child(div().text_center().child(t.warning.replace(
                        "{name}",
                        &dest.path().file_name().unwrap().to_string_lossy(),
                    ))),
            );
        } else if self.printer == 0 {
            frame = frame
                .child(
                    row()
                        .mx(px(18.))
                        .gap(px(10.))
                        .child(label(if self.creating.is_some() {
                            &t.folder_name
                        } else {
                            &t.name
                        }))
                        .child(input),
                )
                .child(
                    row()
                        .mx(px(18.))
                        .my(px(10.))
                        .gap(px(10.))
                        .child(label(&t.where_label))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(self.folder.display().to_string()),
                        )
                        .child(button("parent", &t.parent, false).when(!locked, |d| {
                            d.on_click(cx.listener(|s, _, _, cx| {
                                if let Some(path) = s.folder.parent() {
                                    s.browse(path.to_owned(), false, cx)
                                }
                            }))
                        })),
                )
                .child(body);
        } else {
            frame = frame.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.prompt.name.clone()),
            );
        }
        let verb = if self.confirm.is_some() {
            &t.confirm
        } else if self.creating.is_some() {
            &t.create
        } else if self.printer != 0 {
            &t.print
        } else {
            &t.save
        };
        frame.child(
            row()
                .flex_none()
                .px(px(18.))
                .h(px(61.))
                .gap(px(8.))
                .when(
                    !locked && !self.error && !matches!(self.prompt.preview, Preview::Unavailable),
                    |d| {
                        d.child(
                            button("preview", &t.preview, false)
                                .on_click(cx.listener(|s, _, w, cx| s.review(w, cx))),
                        )
                    },
                )
                .when(!locked && !self.error, |d| {
                    d.child(
                        button("new", &t.folder, false).on_click(cx.listener(|s, _, _, cx| {
                            s.creating = Some(Field::default());
                            s.cursor = None;
                            cx.notify()
                        })),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(rgb(0xcf423e))
                        .when(self.error, |d| d.child(t.error.clone())),
                )
                .child(
                    button("cancel", &t.cancel, false)
                        .on_click(cx.listener(|s, _, w, cx| s.back(w, cx))),
                )
                .child(
                    button("accept", verb, true)
                        .on_click(cx.listener(|s, _, w, cx| s.accept(w, cx))),
                ),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn filenames() {
        assert_eq!(leaf("Árbol", true).as_deref(), Some("Árbol.pdf"));
        assert_eq!(leaf("Report.PDF", true).as_deref(), Some("Report.PDF"));
        for bad in ["..", "a/b", "/root", "x\nx", ".hidden"] {
            assert!(leaf(bad, true).is_none())
        }
    }
}
