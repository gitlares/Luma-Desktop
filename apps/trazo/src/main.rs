//! Trazo: a standalone Luma document window.
mod files;
mod find;
mod recovery;
mod search;
use files::{File, Problem};
use gpdoc::{DocumentSource, EditorConfig, EditorSurface, EditorView, StoredCommand};
use gpdoc_plugin_paragraph::paragraph;
use gpui::{prelude::*, *};
use luma_ui::{WindowAction, lights, row};
use recovery::Draft;
use std::{path::PathBuf, process::Command};

#[derive(Clone, Copy)]
struct Labels {
    lights: [&'static str; 3],
    untitled: &'static str,
    copy: &'static str,
    new: &'static str,
    open: &'static str,
    save: &'static str,
    save_as: &'static str,
    cancel: &'static str,
    discard: &'static str,
    find: &'static str,
    replace: &'static str,
    all: &'static str,
    done: &'static str,
    recovered: &'static str,
    draft_error: &'static str,
    warning: &'static str,
    errors: [&'static str; 5],
}
fn labels(lang: &str) -> Labels {
    if lang.split(['-', '_', '.']).next() == Some("es") {
        Labels {
            lights: ["Cerrar", "Minimizar", "Ampliar"],
            untitled: "Sin título",
            copy: " (copia)",
            new: "Nuevo",
            open: "Abrir",
            save: "Guardar",
            save_as: "Guardar como",
            cancel: "Cancelar",
            discard: "Descartar",
            find: "Buscar",
            replace: "Reemplazar",
            all: "Todo",
            done: "Listo",
            recovered: "Recuperado",
            draft_error: "No se pudo actualizar la copia de recuperación. Guarda el documento.",
            warning: "Hay cambios sin guardar.",
            errors: [
                "Usa TXT en UTF-8 o RTF básico compatible.",
                "El archivo ya existe o cambió. Guarda con otro nombre.",
                "No se pudo acceder al archivo.",
                "El documento supera el límite de esta versión.",
                "Guarda como .rtf para conservar el formato.",
            ],
        }
    } else {
        Labels {
            lights: ["Close", "Minimize", "Zoom"],
            untitled: "Untitled",
            copy: " (copy)",
            new: "New",
            open: "Open",
            save: "Save",
            save_as: "Save As",
            cancel: "Cancel",
            discard: "Discard",
            find: "Find",
            replace: "Replace",
            all: "All",
            done: "Done",
            recovered: "Recovered",
            draft_error: "Could not update the recovery copy. Save your document.",
            warning: "You have unsaved changes.",
            errors: [
                "Use UTF-8 TXT or supported basic RTF.",
                "File already exists or changed. Save under a different name.",
                "Could not access the file.",
                "This document exceeds the current limits.",
                "Save as .rtf to keep formatting.",
            ],
        }
    }
}
impl Labels {
    fn error(self, p: Problem) -> &'static str {
        self.errors[match p {
            Problem::Unsupported => 0,
            Problem::Conflict => 1,
            Problem::Io => 2,
            Problem::TooLarge => 3,
            Problem::Styled => 4,
        }]
    }
}

fn config() -> EditorConfig {
    // Literal punctuation must survive typing and pasting, including Markdown source.
    let bold = gpdoc_plugin_bold::bold().extend(|p| {
        p.input_rules().double_asterisk().disable();
        p.input_rules().double_underscore().disable();
        p.paste_rules().double_asterisk().disable();
        p.paste_rules().double_underscore().disable();
    });
    let italic = gpdoc_plugin_italic::italic().extend(|p| {
        p.input_rules().asterisk().disable();
        p.input_rules().underscore().disable();
        p.paste_rules().asterisk().disable();
        p.paste_rules().underscore().disable();
    });
    EditorConfig::builder()
        .plugin(paragraph())
        .plugin(bold)
        .plugin(italic)
        .plugin(gpdoc_plugin_underline::underline())
        .build()
        .expect("Trazo schema")
}
#[derive(Clone, Copy, PartialEq)]
enum TaskKind {
    New,
    Open,
    Save,
    SaveAs,
    Close,
    Cancel,
    Discard,
    Submit,
    Bold,
    Italic,
    Underline,
    Find,
    Next,
    Previous,
    Replace,
    ReplaceAll,
}
use TaskKind::*;
struct TrazoWindow {
    labels: Labels,
    file: File,
    editor: Entity<EditorView>,
    saved: gpdoc::Node,
    observed: gpdoc::Node,
    draft: Option<Draft>,
    recovered: bool,
    pending: bool,
    draft_error: bool,
    field: Option<(TaskKind, Entity<EditorView>)>,
    search: Option<search::Search>,
    closing: bool,
    error: Option<Problem>,
}
impl TrazoWindow {
    fn dirty(&self, cx: &App) -> bool {
        self.recovered || self.editor.read(cx).editor().document().root() != &self.saved
    }
    fn clear_draft(&mut self) -> Result<(), Problem> {
        if let Some(draft) = &self.draft {
            draft.remove()?;
        }
        self.draft = None;
        self.draft_error = false;
        Ok(())
    }
    fn checkpoint(&mut self, cx: &App) -> Result<(), Problem> {
        if !self.dirty(cx) {
            return self.clear_draft();
        }
        let data = self
            .editor
            .read(cx)
            .editor()
            .document()
            .to_json()
            .map_err(|_| Problem::Io)?;
        if self.draft.is_none() {
            self.draft = Some(Draft::create(&recovery::directory().ok_or(Problem::Io)?)?);
        }
        self.draft.as_mut().unwrap().snapshot(&data)?;
        Ok(())
    }
    fn edited(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let view = self.editor.read(cx);
        let root = view.editor().document().root();
        if view.is_composing() || root.ptr_eq(&self.observed) {
            return;
        }
        self.observed = root.clone();
        if self.pending {
            return;
        }
        // One timer per burst. Continuous typing still reaches the disk every two seconds.
        self.pending = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(2))
                .await;
            let _ = this.update(cx, |s, cx| {
                s.pending = false;
                s.draft_error = s.checkpoint(cx).is_err();
                cx.notify();
            });
        })
        .detach();
    }
    fn title(&self, cx: &App) -> String {
        let name = self
            .file
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or(if self.recovered {
                self.labels.recovered
            } else {
                self.labels.untitled
            });
        let copy = if self.file.imported {
            self.labels.copy
        } else {
            ""
        };
        format!(
            "{name}{copy}{} — Trazo",
            if self.dirty(cx) { " •" } else { "" }
        )
    }
    fn focus(&self, w: &mut Window, cx: &mut Context<Self>) {
        let target = self.field.as_ref().map(|(_, f)| f).unwrap_or(&self.editor);
        target.update(cx, |e, cx| e.focus_in(w, cx));
    }
    fn prompt(&mut self, which: TaskKind, w: &mut Window, cx: &mut Context<Self>) {
        self.search = None;
        let folder = self
            .file
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let start = if which == Open {
            format!("{}/", folder.display())
        } else {
            folder
                .join(format!("{}.rtf", self.labels.untitled))
                .display()
                .to_string()
        };
        let cfg = EditorConfig::builder().plugin(paragraph()).build().unwrap();
        let entry = cfg
            .open(
                DocumentSource::Blocks(vec![gpdoc::Node::textblock("paragraph", start)]),
                cx,
            )
            .unwrap();
        entry.update(cx, |editor, cx| {
            let end = gpdoc::DocPos(editor.editor().document().size() - 1);
            let selection = if which == Open {
                gpdoc::Selection::caret(end)
            } else {
                let stem = self.labels.untitled.encode_utf16().count();
                gpdoc::Selection::Text {
                    anchor: gpdoc::DocPos(end.0 - stem - 4),
                    head: gpdoc::DocPos(end.0 - 4),
                }
            };
            let _ = editor.select_document(selection, w, cx);
        });
        self.field = Some((which, entry));
        self.focus(w, cx);
    }
    fn save(
        &mut self,
        path: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Problem> {
        let view = self.editor.read(cx);
        if view.is_composing() {
            return Err(Problem::Unsupported);
        }
        let doc = view.editor().document();
        self.file.save(path, doc)?;
        self.saved = doc.root().clone();
        self.recovered = false;
        self.clear_draft()?;
        self.field = None;
        if self.closing {
            w.remove_window()
        } else {
            self.focus(w, cx)
        }
        Ok(())
    }
    fn spawn(&self, path: Option<PathBuf>) -> Result<(), Problem> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg(path.unwrap_or_else(|| PathBuf::from("--new")))
            .spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    fn act(&mut self, action: TaskKind, w: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        if let Err(e) = self.perform(action, w, cx) {
            self.error = Some(e)
        }
        cx.notify();
    }
    fn perform(
        &mut self,
        action: TaskKind,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Problem> {
        if matches!(action, Open | SaveAs | Close | Cancel) {
            self.search = None;
        }
        match action {
            Find => {
                let panel = self.search.get_or_insert_with(|| search::Search::new(cx));
                panel.query.update(cx, |e, cx| e.focus_in(w, cx));
            }
            Next | Previous | Replace | ReplaceAll => {
                if let Some(panel) = &mut self.search {
                    panel.run(action, &self.editor, w, cx)?;
                }
            }
            New => self.spawn(None)?,
            Open | SaveAs => self.prompt(action, w, cx),
            Submit => {
                let Some((mode, field)) = &self.field else {
                    return Ok(());
                };
                let doc = field.read(cx).editor().document();
                if doc.blocks().len() != 1 {
                    return Err(Problem::Unsupported);
                }
                let name = doc.blocks()[0].text_content();
                if name.is_empty() {
                    return Err(Problem::Unsupported);
                }
                let path = PathBuf::from(name);
                if *mode == Open {
                    File::open(path.clone())?;
                    self.spawn(Some(path))?;
                    self.field = None;
                    self.focus(w, cx);
                } else {
                    self.save(path, w, cx)?
                }
            }
            Save => {
                if let Some(path) = self.file.path.clone().filter(|_| !self.file.imported) {
                    self.save(path, w, cx)?
                } else {
                    self.prompt(SaveAs, w, cx)
                }
            }
            Close => {
                if self.dirty(cx) {
                    self.field = None;
                    self.closing = true;
                } else {
                    self.clear_draft()?;
                    w.remove_window()
                }
            }
            Cancel => {
                self.field = None;
                self.closing = false;
                self.focus(w, cx)
            }
            Discard => {
                self.clear_draft()?;
                w.remove_window()
            }
            Bold | Italic | Underline => {
                let command = match action {
                    Bold => StoredCommand::new(gpdoc_plugin_bold::Toggle),
                    Italic => StoredCommand::new(gpdoc_plugin_italic::Toggle),
                    _ => StoredCommand::new(gpdoc_plugin_underline::Toggle),
                };
                self.editor
                    .update(cx, |e, cx| {
                        e.focus_in(w, cx);
                        e.run_stored(&command, w, cx)
                    })
                    .map_err(|_| Problem::Unsupported)?;
            }
        }
        Ok(())
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let m = k.modifiers;
        let key = k.key.as_str();
        let document_focused = || {
            self.field.is_none()
                && !self.closing
                && !self.search.as_ref().is_some_and(|s| s.focused(w, cx))
        };
        let action = if (m.platform || m.control) && !m.alt {
            match key {
                "w" | "q" => Close,
                "s" if self.field.is_some() => Submit,
                "s" if m.shift => SaveAs,
                "s" => Save,
                "o" if !self.closing => Open,
                "n" => New,
                "f" if self.field.is_none() && !self.closing => Find,
                "g" if self.search.is_some() => {
                    if m.shift {
                        Previous
                    } else {
                        Next
                    }
                }
                "b" if document_focused() => Bold,
                "i" if document_focused() => Italic,
                "u" if document_focused() => Underline,
                "a" | "c" | "x" | "v" | "z" if m.platform && cfg!(target_os = "linux") => {
                    let mut translated = k.clone();
                    translated.modifiers.platform = false;
                    translated.modifiers.control = true;
                    translated.key_char = None;
                    cx.stop_propagation();
                    w.prevent_default();
                    w.defer(cx, move |w, cx| {
                        w.dispatch_keystroke(translated, cx);
                    });
                    return;
                }
                _ => return,
            }
        } else {
            return;
        };
        cx.stop_propagation();
        w.prevent_default();
        self.act(action, w, cx);
    }
    fn button(
        &self,
        label: &'static str,
        action: TaskKind,
        active: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        row()
            .id(label)
            .h(px(29.))
            .min_w(px(30.))
            .px(px(8.))
            .rounded(px(6.))
            .justify_center()
            .text_size(px(13.))
            .cursor_pointer()
            .when(active, |s| s.bg(rgb(0x6747ce)).text_color(white()))
            .when(!active, |s| s.hover(|s| s.bg(rgb(0xe7e5ef))))
            .when(action == Bold, |s| s.font_weight(FontWeight::BOLD))
            .when(action == Italic, |s| s.italic())
            .when(action == Underline, |s| s.underline())
            .on_mouse_down(MouseButton::Left, |_, w, cx| {
                w.prevent_default();
                cx.stop_propagation()
            })
            .on_click(cx.listener(move |s, _, w, cx| s.act(action, w, cx)))
            .child(label)
            .into_any_element()
    }
}
impl Render for TrazoWindow {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = self.labels;
        let title = self.title(cx);
        if w.window_title() != title {
            w.set_window_title(&title)
        }
        let weak = cx.weak_entity();
        let top = row()
            .w_full()
            .h(px(50.))
            .flex_shrink_0()
            .bg(rgb(0xf4f3f8))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
            .child(lights(w, l.lights, move |a, w, cx| match a {
                WindowAction::Close => {
                    let _ = weak.update(cx, |s, cx| s.act(Close, w, cx));
                }
                WindowAction::Hide => w.minimize_window(),
                WindowAction::Full => w.zoom_window(),
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(14.))
                    .child(title),
            )
            .child(div().w(px(84.)));
        let mut bar = row()
            .bg(rgb(0xfaf9fc))
            .px(px(14.))
            .gap(px(4.))
            .h(px(42.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(0xe1e0e8));
        if let Some((mode, entry)) = &self.field {
            bar = bar
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(30.))
                        .bg(white())
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(0x8867e5))
                        .child(
                            EditorSurface::new(entry)
                                .text_size(px(14.))
                                .layout(|d| d.px(px(7.)).py(px(3.))),
                        ),
                )
                .child(self.button(l.cancel, Cancel, false, cx))
                .child(self.button(
                    if *mode == Open { l.open } else { l.save },
                    Submit,
                    true,
                    cx,
                ));
        } else if self.closing {
            bar = bar
                .child(div().flex_1().text_size(px(13.)).child(l.warning))
                .child(self.button(l.cancel, Cancel, false, cx))
                .child(self.button(l.discard, Discard, false, cx))
                .child(self.button(l.save, Save, true, cx));
        } else {
            for (label, action) in [
                (l.new, New),
                (l.open, Open),
                (l.save, Save),
                (l.save_as, SaveAs),
                (l.find, Find),
            ] {
                bar = bar.child(self.button(label, action, false, cx))
            }
            bar = bar.child(div().flex_1());
            for (label, action, mark) in [
                ("B", Bold, "bold"),
                ("I", Italic, "italic"),
                ("U", Underline, "underline"),
            ] {
                let active = self
                    .editor
                    .read(cx)
                    .editor()
                    .mark_active(mark)
                    .unwrap_or(false);
                bar = bar.child(self.button(label, action, active, cx))
            }
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(white())
            .rounded(px(13.))
            .overflow_hidden()
            .font_family("Inter")
            .text_color(rgb(0x242337))
            .capture_key_down(cx.listener(Self::key))
            .child(top)
            .child(bar)
            .when_some(self.search.as_ref(), |d, search| {
                d.child(self.search_bar(search, w, cx))
            })
            .when(self.draft_error, |d| {
                d.child(
                    div()
                        .px(px(20.))
                        .py(px(6.))
                        .text_size(px(13.))
                        .text_color(rgb(0x962a32))
                        .child(l.draft_error),
                )
            })
            .when_some(self.error, |d, e| {
                d.child(
                    div()
                        .px(px(20.))
                        .py(px(6.))
                        .text_size(px(13.))
                        .text_color(rgb(0x962a32))
                        .bg(rgb(0xffefed))
                        .child(l.error(e)),
                )
            })
            .child(
                div().flex_1().min_h_0().child(
                    EditorSurface::new(&self.editor)
                        .text_size(px(17.))
                        .line_height(px(26.))
                        .layout(|d| d.px(px(34.)).py(px(26.))),
                ),
            )
    }
}
fn main() {
    let lang = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty()))
        .unwrap_or_default();
    let l = labels(&lang);
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    let attempt_recovery = path.is_none();
    let path = path.filter(|p| p != std::path::Path::new("--new"));
    let (file, source, error) = match path.map(File::open).transpose() {
        Ok(Some((file, json))) => (file, Some(json), None),
        Ok(None) => (File::default(), None, None),
        Err(e) => (File::default(), None, Some(e)),
    };
    gpui_platform::application().run(move |cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(
            WindowOptions {
                app_id: Some("org.luma.Trazo".into()),
                titlebar: None,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(740.), px(510.)),
                    cx,
                ))),
                window_min_size: Some(size(px(500.), px(265.))),
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |w, cx| {
                let cfg = config();
                let (draft, source) = if attempt_recovery
                    && let Some((draft, data)) =
                        recovery::directory().and_then(|dir| Draft::latest(&dir, &cfg))
                {
                    (Some(draft), Some(data))
                } else {
                    (None, source)
                };
                let opened = cfg.open(
                    source
                        .as_deref()
                        .map(DocumentSource::Json)
                        .unwrap_or(DocumentSource::Empty),
                    cx,
                );
                let (editor, file, error) = match opened {
                    Ok(editor) => (editor, file, error),
                    Err(_) => (
                        cfg.open(DocumentSource::Empty, cx)
                            .expect("empty paragraph"),
                        File::default(),
                        Some(Problem::Unsupported),
                    ),
                };
                let saved = editor.read(cx).editor().document().root().clone();
                cx.new(|cx| {
                    // GPDoc binds Enter and Escape before ordinary key listeners.
                    // Only override these bindings while a document prompt is active.
                    let prompt = cx.weak_entity();
                    cx.intercept_keystrokes(move |event, w, cx| {
                        let key = event.keystroke.key.as_str();
                        if !matches!(key, "escape" | "enter" | "tab") {
                            return;
                        }
                        let _ = prompt.update(cx, |s: &mut TrazoWindow, cx| {
                            if key == "tab"
                                && let Some(panel) = &s.search
                                && panel.focused(w, cx)
                            {
                                cx.stop_propagation();
                                w.prevent_default();
                                panel.tab(w, cx);
                                cx.notify();
                                return;
                            }
                            let action = match key {
                                "enter" if s.search.is_some() => {
                                    let Some(action) = s
                                        .search
                                        .as_ref()
                                        .and_then(|p| p.enter(&event.keystroke, w, cx))
                                    else {
                                        return;
                                    };
                                    action
                                }
                                "escape" if s.search.is_some() => Cancel,
                                "escape" if s.field.is_some() || s.closing || s.error.is_some() => {
                                    Cancel
                                }
                                "enter"
                                    if s.field.as_ref().is_some_and(|(_, e)| {
                                        e.read(cx).focus_handle(cx).is_focused(w)
                                            && !e.read(cx).is_composing()
                                    }) =>
                                {
                                    Submit
                                }
                                _ => return,
                            };
                            cx.stop_propagation();
                            w.prevent_default();
                            s.act(action, w, cx);
                        });
                    })
                    .detach();
                    let weak = cx.weak_entity();
                    w.on_window_should_close(cx, move |_, cx| {
                        weak.update(cx, |s: &mut TrazoWindow, cx| {
                            if !s.dirty(cx) {
                                return s.clear_draft().is_ok();
                            }
                            s.field = None;
                            s.search = None;
                            s.closing = true;
                            cx.notify();
                            false
                        })
                        .unwrap_or(true)
                    });
                    cx.observe(&editor, |s: &mut TrazoWindow, _, cx| s.edited(cx))
                        .detach();
                    cx.observe_window_activation(w, |_: &mut TrazoWindow, _, cx| cx.notify())
                        .detach();
                    let view = TrazoWindow {
                        labels: l,
                        file,
                        editor,
                        observed: saved.clone(),
                        saved,
                        pending: false,
                        recovered: draft.is_some(),
                        draft,
                        draft_error: false,
                        field: None,
                        search: None,
                        closing: false,
                        error,
                    };
                    view.focus(w, cx);
                    view
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true)
    });
}
