use super::*;

pub(super) struct Search {
    pub query: Entity<EditorView>,
    replacement: Entity<EditorView>,
    status: String,
    options: find::Options,
}
impl Search {
    pub fn new(cx: &mut App) -> Self {
        let cfg = EditorConfig::builder().plugin(paragraph()).build().unwrap();
        Self {
            query: cfg.open(DocumentSource::Empty, cx).unwrap(),
            replacement: cfg.open(DocumentSource::Empty, cx).unwrap(),
            status: String::new(),
            options: Default::default(),
        }
    }
    pub fn enter(&self, k: &Keystroke, w: &Window, cx: &App) -> Option<TaskKind> {
        let field = [&self.query, &self.replacement]
            .into_iter()
            .find(|e| e.read(cx).focus_handle(cx).is_focused(w))?;
        if field.read(cx).is_composing() {
            return None;
        }
        Some(if k.modifiers.shift {
            Previous
        } else if self.replacement.read(cx).focus_handle(cx).is_focused(w) {
            if k.modifiers.platform || k.modifiers.control {
                ReplaceAll
            } else {
                Replace
            }
        } else {
            Next
        })
    }
    pub fn focused(&self, w: &Window, cx: &App) -> bool {
        [&self.query, &self.replacement]
            .into_iter()
            .any(|e| e.read(cx).focus_handle(cx).is_focused(w))
    }
    pub fn tab(&self, w: &mut Window, cx: &mut App) {
        let dest = if self.query.read(cx).focus_handle(cx).is_focused(w) || !self.focused(w, cx) {
            &self.replacement
        } else {
            &self.query
        };
        dest.update(cx, |e, cx| e.focus_in(w, cx));
    }
    pub fn run(
        &mut self,
        action: TaskKind,
        editor: &Entity<EditorView>,
        w: &mut Window,
        cx: &mut App,
    ) -> Result<(), Problem> {
        let value = |field: &Entity<EditorView>| {
            let doc = field.read(cx).editor().document();
            if doc.blocks().len() != 1 {
                return Err(Problem::Unsupported);
            }
            Ok(doc.blocks()[0].text_content())
        };
        let term = value(&self.query)?;
        let new = value(&self.replacement)?;
        let view = editor.read(cx);
        if view.is_composing() {
            return Ok(());
        }
        let doc = view.editor().document();
        let selected = view.editor().selection().bounds(doc);
        match action {
            IgnoreCase => self.options.ignore_case ^= true,
            WholeWords => self.options.whole_words ^= true,
            _ => {}
        }
        let hits = find::matches(doc, &term, self.options);
        let total = hits.len();
        if total == 0 {
            self.status = "0 / 0".into();
            return Ok(());
        }
        let current = hits.iter().position(|r| *r == selected);
        if matches!(action, IgnoreCase | WholeWords)
            && let Some(i) = current
        {
            self.status = format!("{} / {total}", i + 1);
            return Ok(());
        }
        if action == ReplaceAll || (action == Replace && current.is_some()) {
            let count = if action == ReplaceAll { total } else { 1 };
            if count > 2000 || new.len().saturating_mul(count) > 2 * 1024 * 1024 {
                return Err(Problem::TooLarge);
            }
            let mut tx = view.editor().transaction();
            for (i, range) in hits.iter().enumerate().rev() {
                if matches!(action, IgnoreCase | WholeWords)
                    && let Some(i) = current
                {
                    self.status = format!("{} / {total}", i + 1);
                    return Ok(());
                }
                if action == ReplaceAll || Some(i) == current {
                    tx.push(
                        find::replacement(doc, range.clone(), &new)
                            .map_err(|_| Problem::Unsupported)?,
                    );
                }
            }
            if let Some(i) = current.filter(|_| action == Replace) {
                tx.select(gpdoc::Selection::caret(gpdoc::DocPos(
                    hits[i].start.0 + new.encode_utf16().count(),
                )));
            }
            editor
                .update(cx, |v, cx| v.apply_node_view(tx, w, cx))
                .map_err(|_| Problem::Unsupported)?;
            if action == ReplaceAll {
                self.status = format!("✓ {count}");
                return Ok(());
            }
            return self.run(Next, editor, w, cx);
        }
        let i = find::index(&hits, selected, action == Previous);
        editor
            .update(cx, |v, cx| {
                v.select_document(find::select(&hits[i]), w, cx)?;

                Ok::<_, gpdoc::Error>(())
            })
            .map_err(|_| Problem::Unsupported)?;
        self.status = format!("{} / {total}", i + 1);
        Ok(())
    }
}

impl TrazoWindow {
    pub(super) fn search_bar(&self, search: &Search, w: &Window, cx: &Context<Self>) -> Div {
        let l = self.labels;
        let field = |e: &Entity<EditorView>| {
            div()
                .min_w_0()
                .flex_1()
                .h(px(29.))
                .bg(white())
                .rounded_md()
                .border_1()
                .border_color(rgb(if e.read(cx).focus_handle(cx).is_focused(w) {
                    0x8867e5
                } else {
                    0xdad7e6
                }))
                .child(
                    EditorSurface::new(e)
                        .text_size(px(14.))
                        .layout(|d| d.px(px(7.)).py(px(3.))),
                )
        };
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(14.))
            .py(px(7.))
            .bg(rgb(0xf8f7fc))
            .border_b_1()
            .border_color(rgb(0xe1e0e8))
            .text_size(px(13.))
            .flex_shrink_0()
            .child(
                row()
                    .gap(px(6.))
                    .child(div().w(px(78.)).child(l.find))
                    .child(field(&search.query))
                    .child(div().text_color(rgb(0x655b78)).child(search.status.clone()))
                    .child(self.button("↑", Previous, false, cx))
                    .child(self.button("↓", Next, false, cx))
                    .child(self.button(l.done, Cancel, false, cx)),
            )
            .child(
                row()
                    .gap(px(6.))
                    .child(div().w(px(78.)).child(l.replace))
                    .child(field(&search.replacement))
                    .child(self.button(l.replace, Replace, false, cx))
                    .child(self.button(l.all, ReplaceAll, false, cx)),
            )
            .child(
                row()
                    .pl(px(84.))
                    .gap(px(6.))
                    .child(self.button(l.ignore_case, IgnoreCase, search.options.ignore_case, cx))
                    .child(self.button(l.whole_words, WholeWords, search.options.whole_words, cx)),
            )
    }
}
