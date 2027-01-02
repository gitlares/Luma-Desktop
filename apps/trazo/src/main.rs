//! Trazo: a standalone Luma document window.
mod app;
mod files;
mod find;
mod picker;
mod recovery;
mod search;
use files::{File, Problem};
use gpdoc::{DocumentSource, EditorConfig, EditorSurface, EditorView, StoredCommand};
use gpdoc_plugin_paragraph::paragraph;
use gpui::{prelude::*, *};
use luma_ui::{WindowAction, lights, row};
use recovery::Draft;
use std::path::PathBuf;

#[derive(Clone, Copy)]
struct Labels {
    lights: [&'static str; 3],
    untitled: &'static str,
    copy: &'static str,
    new: &'static str,
    open: &'static str,
    save: &'static str,
    print: &'static str,
    export_pdf: &'static str,
    save_as: &'static str,
    folder: &'static str,
    parent: &'static str,
    empty: &'static str,
    loading: &'static str,
    name: &'static str,
    path_label: &'static str,
    cancel: &'static str,
    discard: &'static str,
    find: &'static str,
    replace: &'static str,
    all: &'static str,
    ignore_case: &'static str,
    whole_words: &'static str,
    done: &'static str,
    recovered: &'static str,
    draft_error: &'static str,
    warning: &'static str,
    errors: [&'static str; 7],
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
            print: "Imprimir…",
            export_pdf: "Exportar PDF",
            folder: "Carpeta",
            parent: "↑ Subir",
            empty: "No hay documentos compatibles",
            loading: "Cargando…",
            name: "Nombre",
            path_label: "Archivo",
            cancel: "Cancelar",
            discard: "Descartar",
            find: "Buscar",
            replace: "Reemplazar",
            all: "Todo",
            ignore_case: "Ignorar mayúsculas",
            whole_words: "Palabras completas",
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
                "Usa .pdf y comprueba que la fuente admita todos los caracteres.",
                "No se pudo imprimir. Comprueba la sesión de Luma y el destino.",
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
            print: "Print…",
            export_pdf: "Export PDF",
            folder: "Folder",
            parent: "↑ Up",
            empty: "No supported documents",
            loading: "Loading…",
            name: "Name",
            path_label: "File",
            cancel: "Cancel",
            discard: "Discard",
            find: "Find",
            replace: "Replace",
            all: "All",
            ignore_case: "Ignore case",
            whole_words: "Whole words",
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
                "Use .pdf and check that the font supports all characters.",
                "Could not print. Check the Luma session and destination.",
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
            Problem::Pdf => 5,
            Problem::Printing => 6,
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
    Quit,
    Recover,
    Later,
    New,
    Open,
    Save,
    SaveAs,
    ExportPdf,
    Print,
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
    IgnoreCase,
    WholeWords,
}
use TaskKind::*;
struct TrazoWindow {
    labels: Labels,
    file: File,
    editor: Entity<EditorView>,
    saved: gpdoc::Node,
    observed: gpdoc::Node,
    draft: Option<Draft>,
    awaiting: Option<String>,
    printing: Option<Task<()>>,
    saving: bool,
    writing: bool,
    after_write: Option<TaskKind>,
    approved: Option<gpdoc::Node>,
    handle: AnyWindowHandle,
    _keys: Subscription,
    recovered: bool,
    pending: bool,
    draft_error: bool,
    field: Option<picker::Picker>,
    search: Option<search::Search>,
    closing: bool,
    error: Option<Problem>,
}
impl TrazoWindow {
    fn dirty(&self, cx: &App) -> bool {
        self.recovered || self.editor.read(cx).editor().document().root() != &self.saved
    }
    // Serialize snapshot updates and removals for this document only.
    fn checkpoint(&mut self, then: Option<TaskKind>, cx: &mut Context<Self>) {
        if then == Some(Discard) {
            self.saving = true;
        }
        if self.writing {
            if then.is_some() {
                self.after_write = then;
            }
            return;
        }
        let data = if then.is_none() && self.dirty(cx) {
            match self.editor.read(cx).editor().document().to_json() {
                Ok(data) => Some(data),
                Err(_) => {
                    self.draft_error = true;
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };
        let mut draft = self.draft.take();
        if data.is_none() && draft.is_none() {
            self.complete(then, cx);
            return;
        }
        self.writing = true;
        let job = cx.background_executor().spawn(async move {
            let result = (|| -> std::io::Result<()> {
                if let Some(data) = data {
                    if draft.is_none() {
                        draft = Some(Draft::create(
                            &recovery::directory().ok_or(std::io::ErrorKind::NotFound)?,
                        )?);
                    }
                    if let Some(d) = draft.as_mut() {
                        d.snapshot(&data)?;
                    }
                } else if let Some(d) = &draft {
                    d.remove()?;
                    draft = None;
                }
                Ok(())
            })();
            (draft, result)
        });
        cx.spawn(async move |this, cx| {
            let (draft, result) = job.await;
            let _ = this.update(cx, |s, cx| {
                s.draft = draft;
                s.writing = false;
                s.draft_error = result.is_err();
                if let Some(next) = s.after_write.take() {
                    s.checkpoint(Some(next), cx)
                } else if result.is_ok() {
                    s.complete(then, cx)
                } else if then.is_some() {
                    s.saving = false;
                    app::cancel(cx);
                }
                cx.notify();
            });
        })
        .detach()
    }
    fn complete(&mut self, then: Option<TaskKind>, cx: &mut Context<Self>) {
        match then {
            Some(Discard) => {
                let h = self.handle;
                cx.defer(move |cx| {
                    let _ = h.update(cx, |_, w, _| w.remove_window());
                });
            }
            Some(Save)
                if (self.closing || cx.global::<app::Session>().quitting) && !self.dirty(cx) =>
            {
                if cx.global::<app::Session>().quitting {
                    cx.defer(app::review)
                } else {
                    self.checkpoint(Some(Discard), cx)
                }
            }
            _ => {}
        }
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
                s.checkpoint(None, cx);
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
            .unwrap_or(if self.recovered || self.awaiting.is_some() {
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
        let target = self
            .field
            .as_ref()
            .map(|p| &p.entry)
            .unwrap_or(&self.editor);
        target.update(cx, |e, cx| e.focus_in(w, cx));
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
        let export = self.field.as_ref().is_some_and(|p| p.mode == ExportPdf);
        let mut file = self.file.clone();
        let doc = doc.clone();
        let saved = doc.root().clone();
        let handle = w.window_handle().downcast::<Self>().ok_or(Problem::Io)?;
        self.saving = true;
        let job = cx.background_executor().spawn(async move {
            let path = std::path::absolute(path)?;
            if export {
                files::export_pdf(&path, &doc)?;
                return Ok(None);
            }
            file.save(path, &doc)?;
            Ok::<_, Problem>(Some(file))
        });
        cx.spawn(async move |_, cx| {
            let result = job.await;
            let _ = handle.update(cx, move |s, w, cx| {
                s.saving = false;
                match result {
                    Ok(None) => {
                        s.field = None;
                        s.focus(w, cx);
                    }
                    Ok(Some(file)) => {
                        s.file = file;
                        s.saved = saved;
                        s.recovered = false;
                        s.field = None;
                        s.focus(w, cx);
                        if !s.dirty(cx) {
                            s.checkpoint(Some(Save), cx)
                        } else {
                            s.checkpoint(None, cx);
                        }
                    }
                    Err(e) => s.error = Some(e),
                }
                cx.notify()
            });
        })
        .detach();
        Ok(())
    }
    fn act(&mut self, action: TaskKind, w: &mut Window, cx: &mut Context<Self>) {
        if self.saving
            || self.after_write == Some(Discard)
            || (self.awaiting.is_some()
                && !matches!(action, Recover | Later | Discard | Cancel | Close | Quit))
        {
            return;
        }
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
        if matches!(action, Open | ExportPdf | SaveAs | Close | Cancel) {
            self.search = None;
        }
        match action {
            Find => {
                let panel = self.search.get_or_insert_with(|| search::Search::new(cx));
                panel.query.update(cx, |e, cx| e.focus_in(w, cx));
            }
            Next | Previous | Replace | ReplaceAll | IgnoreCase | WholeWords => {
                if let Some(panel) = &mut self.search {
                    panel.run(action, &self.editor, w, cx)?;
                }
            }
            New => cx.defer(|cx| app::open(None, cx)),
            Quit => cx.defer(app::review),
            Recover => {
                if let Some(data) = self.awaiting.take() {
                    self.editor = config()
                        .open(DocumentSource::Json(&data), cx)
                        .map_err(|_| Problem::Unsupported)?;
                    self.observed = self.editor.read(cx).editor().document().root().clone();
                    cx.observe(&self.editor, |s, _, cx| s.edited(cx)).detach();
                    self.recovered = true;
                    self.focus(w, cx);
                }
            }
            Later => w.remove_window(),
            Print => {
                if self.printing.is_some() {
                    return Ok(());
                }
                let view = self.editor.read(cx);
                if view.is_composing() {
                    return Err(Problem::Unsupported);
                }
                let doc = view.editor().document().clone();
                let name = self
                    .file
                    .path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .and_then(|s| s.to_str())
                    .unwrap_or(self.labels.untitled)
                    .to_owned();
                self.printing = Some(cx.spawn(async move |this, cx| {
                    let snapshot = cx
                        .background_executor()
                        .spawn(async move { files::pdf_content(&doc) })
                        .await;
                    let result = match snapshot {
                        Ok(content) => luma_pdf::print::submit(name, move |layout| {
                            luma_pdf::export::compose_print(&content, layout)
                        })
                        .await
                        .map_err(|_| Problem::Printing),
                        Err(problem) => Err(problem),
                    };
                    let _ = this.update(cx, |s, cx| {
                        s.printing = None;
                        if let Err(problem) = result {
                            s.error = Some(problem)
                        }
                        cx.notify()
                    });
                }));
            }
            Open | ExportPdf | SaveAs => self.prompt(action, w, cx),
            Submit => {
                let Some(picker) = &self.field else {
                    return Ok(());
                };
                let path = match picker.chosen() {
                    Some((path, true)) => {
                        self.browse(path, w, cx);
                        return Ok(());
                    }
                    Some((path, false)) => path,
                    None => picker.path(cx)?,
                };
                if picker.mode == Open {
                    cx.defer(move |cx| app::open(Some(path), cx));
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
                if self.awaiting.is_some() {
                    w.remove_window()
                } else if self.dirty(cx) {
                    self.field = None;
                    self.closing = true;
                } else {
                    self.checkpoint(Some(Discard), cx)
                }
            }
            Cancel => {
                if self.awaiting.is_some() {
                    w.remove_window();
                    return Ok(());
                }
                if self.closing {
                    app::cancel(cx);
                }
                self.field = None;
                self.closing = false;
                self.focus(w, cx)
            }
            Discard => {
                if cx.global::<app::Session>().quitting {
                    self.approved = Some(self.editor.read(cx).editor().document().root().clone());
                    cx.defer(app::review)
                } else {
                    self.checkpoint(Some(Discard), cx)
                }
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
        if let Some(p) = self.field.as_mut()
            && !matches!(key, "enter" | "up" | "down" | "escape")
            && !(key == "s" && (m.platform || m.control))
            && p.selected.take().is_some()
        {
            cx.notify();
        }
        let document_focused = || {
            self.field.is_none()
                && !self.closing
                && !self.search.as_ref().is_some_and(|s| s.focused(w, cx))
        };
        let action = if (m.platform || m.control) && !m.alt {
            match key {
                "w" => Close,
                "q" => Quit,
                "s" if self.field.is_some() => Submit,
                "p" if !m.shift && !e.is_held && self.field.is_none() && !self.closing => Print,
                "e" if m.shift && document_focused() => ExportPdf,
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
        // GPUI clips children to rectangular bounds. Round the painted title bar too.
        let radius = px(13.);
        let top = row()
            .rounded_t(radius)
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
        if let Some(p) = &self.field {
            bar = bar
                .child(div().text_size(px(13.)).child(if p.mode == Open {
                    l.path_label
                } else {
                    l.name
                }))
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
                            EditorSurface::new(&p.entry)
                                .text_size(px(14.))
                                .layout(|d| d.px(px(7.)).py(px(3.))),
                        ),
                )
                .child(self.button(l.cancel, Cancel, false, cx))
                .child(self.button(
                    match p.mode {
                        Open => l.open,
                        ExportPdf => l.export_pdf,
                        _ => l.save,
                    },
                    Submit,
                    true,
                    cx,
                ));
        } else if self.awaiting.is_some() {
            let es = l.cancel == "Cancelar";
            bar = bar
                .child(div().flex_1().child(if es {
                    "¿Recuperar borrador?"
                } else {
                    "Recover draft?"
                }))
                .child(self.button(if es { "Después" } else { "Later" }, Later, false, cx))
                .child(self.button(l.discard, Discard, false, cx))
                .child(self.button(if es { "Recuperar" } else { "Recover" }, Recover, true, cx));
        } else if self.closing {
            bar = bar
                .child(div().flex_1().text_size(px(13.)).child(l.warning))
                .child(self.button(l.cancel, Cancel, false, cx))
                .child(self.button(l.discard, Discard, false, cx))
                .child(self.button(l.save, Save, true, cx));
        } else {
            let compact = f32::from(w.viewport_size().width) < 690.;
            for (label, action) in [
                (l.new, New),
                (l.open, Open),
                (l.save, Save),
                (l.save_as, SaveAs),
                (l.export_pdf, ExportPdf),
                (l.print, Print),
                (l.find, Find),
            ] {
                if compact && matches!(action, SaveAs | ExportPdf) {
                    continue;
                }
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
        if self.awaiting.is_some() {
            return div()
                .size_full()
                .bg(white())
                .rounded(radius)
                .overflow_hidden()
                .child(top)
                .child(bar);
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(white())
            .rounded(radius)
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
            .when_some(self.field.as_ref(), |d, p| d.child(self.picker_view(p, cx)))
            .when(self.field.is_none(), |d| {
                d.child(
                    div().flex_1().min_h_0().child(
                        EditorSurface::new(&self.editor)
                            .text_size(px(17.))
                            .line_height(px(26.))
                            .layout(|d| d.px(px(34.)).py(px(26.))),
                    ),
                )
            })
    }
}
fn main() -> std::io::Result<()> {
    let lang = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty()))
        .unwrap_or_default();
    let l = labels(&lang);
    app::run(l)
}
fn window(
    file: File,
    source: Option<String>,
    error: Option<Problem>,
    draft: Option<Draft>,
    cx: &mut App,
) {
    let l = cx.global::<app::Session>().labels;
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
            let (awaiting, source) = if draft.is_some() {
                (source, None)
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
                let id = w.window_handle().window_id();
                let keys = cx.intercept_keystrokes(move |event, w, cx| {
                    if w.window_handle().window_id() != id {
                        return;
                    }
                    let key = event.keystroke.key.as_str();
                    if !matches!(key, "escape" | "enter" | "tab" | "up" | "down") {
                        return;
                    }
                    let _ = prompt.update(cx, |s: &mut TrazoWindow, cx| {
                        if matches!(key, "up" | "down")
                            && let Some(p) = &mut s.field
                            && !p.entry.read(cx).is_composing()
                        {
                            cx.stop_propagation();
                            w.prevent_default();
                            p.move_selection(key == "down");
                            cx.notify();
                            return;
                        }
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
                            "enter" if s.awaiting.is_some() => Recover,
                            "escape" if s.awaiting.is_some() => Later,
                            "enter" if s.closing && s.field.is_none() => Save,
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
                                if s.field.as_ref().is_some_and(|p| {
                                    p.entry.read(cx).focus_handle(cx).is_focused(w)
                                        && !p.entry.read(cx).is_composing()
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
                });
                let weak = cx.weak_entity();
                w.on_window_should_close(cx, move |w, cx| {
                    let _ = weak.update(cx, |s: &mut TrazoWindow, cx| s.act(Close, w, cx));
                    false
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
                    recovered: false,
                    awaiting,
                    writing: false,
                    after_write: None,
                    printing: None,
                    saving: false,
                    approved: None,
                    handle: w.window_handle(),
                    _keys: keys,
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
}
