//! The larger dialogs: batch rename, saved searches, Open With and Settings.
use super::*;
use files::{Scope, StartAt};

impl Finder {
    fn choice(&self, id: impl Into<ElementId>, label: &str, on: bool) -> Stateful<Div> {
        row()
            .id(id)
            .h(px(24.))
            .px(px(9.))
            .flex_none()
            .rounded(px(6.))
            .border_1()
            .border_color(self.colors.line)
            .cursor_pointer()
            .text_size(px(12.))
            .when(on, |d| d.bg(self.colors.accent).text_color(white()))
            .child(label.to_owned())
    }

    fn answer(
        &self,
        id: &'static str,
        label: &str,
        main: bool,
        choice: Option<usize>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        self.choice(id, label, main)
            .h(px(28.))
            .on_click(cx.listener(move |s, _, _, cx| {
                match choice {
                    Some(choice) => s.confirm(choice, cx),
                    None => s.sheet = None,
                }
                cx.notify();
            }))
    }

    fn check(
        &self,
        id: &'static str,
        label: &str,
        on: bool,
        change: fn(&mut files::View),
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        row()
            .id(id)
            .h(px(22.))
            .gap(px(8.))
            .cursor_pointer()
            .child(div().w(px(12.)).child(if on { "✓" } else { "" }))
            .child(label.to_owned())
            .on_click(cx.listener(move |s, _, _, cx| {
                change(&mut s.view);
                s.save_view(cx);
                s.load(s.selection(), cx);
            }))
    }

    pub(super) fn more_sheets(&self, body: Div, sheet: &Sheet, cx: &Context<Self>) -> Div {
        let t = &ui().files;
        let muted = self.colors.muted;
        let buttons = || row().justify_end().gap(px(8.));
        let cancel = || self.answer("cancel", &ui().net_cancel, false, None, cx);
        match sheet {
            Sheet::Batch {
                names,
                mode,
                fields,
                focus,
                before,
                style,
                ..
            } => {
                let (mode, focus, before, style) = (*mode, *focus, *before, *style);
                let mut tabs = row().gap(px(4.));
                for (i, label) in [&t.replace_text, &t.add_text, &t.format]
                    .into_iter()
                    .enumerate()
                {
                    tabs = tabs.child(self.choice(("batch-mode", i), label, mode == i).on_click(
                        cx.listener(move |s, _, _, cx| {
                            if let Some(Sheet::Batch {
                                mode,
                                focus,
                                fields,
                                ..
                            }) = &mut s.sheet
                            {
                                (*mode, *focus) = (i, 0);
                                *fields = Default::default();
                                cx.notify();
                            }
                        }),
                    ));
                }
                let input = |i: usize, label: &str| {
                    row()
                        .gap(px(8.))
                        .child(div().w(px(130.)).text_color(muted).child(label.to_owned()))
                        .child(
                            div()
                                .id(("batch-field", i))
                                .flex_1()
                                .min_w(px(0.))
                                .child(self.editor(&fields[i], focus == i))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if let Some(Sheet::Batch { focus, .. }) = &mut s.sheet {
                                        *focus = i;
                                        cx.notify();
                                    }
                                })),
                        )
                };
                let mut sheet = body.child(tabs);
                sheet = match mode {
                    0 => sheet
                        .child(input(0, &t.find_label))
                        .child(input(1, &t.replace_with)),
                    1 => sheet.child(input(0, &t.text_to_add)),
                    _ => sheet
                        .child(input(0, &t.custom_name))
                        .child(input(1, &t.start_at)),
                };
                if mode > 0 {
                    let mut place = row().gap(px(4.));
                    for (i, (label, value)) in [(&t.after_name, false), (&t.before_name, true)]
                        .into_iter()
                        .enumerate()
                    {
                        place = place.child(
                            self.choice(("batch-place", i), label, before == value)
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if let Some(Sheet::Batch { before, .. }) = &mut s.sheet {
                                        *before = value;
                                        cx.notify();
                                    }
                                })),
                        );
                    }
                    sheet = sheet.child(place);
                }
                if mode == 2 {
                    let mut styles = row().gap(px(4.));
                    for (i, (label, value)) in [
                        (&t.name_index, Style::Index),
                        (&t.name_counter, Style::Counter),
                        (&t.name_date, Style::Date),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        styles = styles.child(
                            self.choice(("batch-style", i), label, style == value)
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if let Some(Sheet::Batch { style, .. }) = &mut s.sheet {
                                        *style = value;
                                        cx.notify();
                                    }
                                })),
                        );
                    }
                    sheet = sheet.child(styles);
                }
                let example = extra::names(names, &batch(mode, fields, before, style), &today());
                sheet
                    .child(
                        div().text_color(muted).truncate().child(
                            t.example
                                .replace("{name}", example.first().map_or("", |s| s)),
                        ),
                    )
                    .child(buttons().child(cancel()).child(self.answer(
                        "apply-rename",
                        &t.rename,
                        true,
                        Some(1),
                        cx,
                    )))
            }
            Sheet::SaveSearch { name, .. } => body
                .child(strong().child(t.smart_name.clone()))
                .child(self.editor(name, true))
                .child(buttons().child(cancel()).child(self.answer(
                    "save-smart",
                    &t.save,
                    true,
                    Some(1),
                    cx,
                ))),
            Sheet::Extension { .. } => body.child(strong().child(t.ask_extension.clone())).child(
                buttons().child(cancel()).child(self.answer(
                    "new-extension",
                    &t.use_new,
                    true,
                    Some(1),
                    cx,
                )),
            ),
            Sheet::OpenWith { apps, always, .. } => {
                let mark = if *always { "☑" } else { "☐" };
                let mut list = div()
                    .id("handlers")
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col();
                for (i, app) in apps.iter().enumerate() {
                    list = list.child(
                        row()
                            .id(("handler", i))
                            .h(px(32.))
                            .flex_none()
                            .gap(px(9.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .cursor_pointer()
                            .hover(|s| s.bg(self.colors.selection))
                            .child(app.face(22.))
                            .child(app.name.clone())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.confirm(i, cx);
                                cx.notify();
                            })),
                    );
                }
                body.child(strong().child(t.open_with.clone()))
                    .when(apps.is_empty(), |d| {
                        d.child(div().text_color(muted).child(t.no_apps.clone()))
                    })
                    .child(list)
                    .child(
                        div()
                            .id("always-open")
                            .cursor_pointer()
                            .child(format!("{mark} {}", t.always_open))
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(Sheet::OpenWith { always, .. }) = &mut s.sheet {
                                    *always = !*always;
                                    cx.notify();
                                }
                            })),
                    )
                    .child(buttons().child(cancel()))
            }
            Sheet::Settings => {
                let view = &self.view;
                let mut starts = row().gap(px(4.)).flex_wrap();
                for (i, (label, value)) in [
                    (&ui().home, StartAt::Home),
                    (&t.recents, StartAt::Recents),
                    (&t.desktop, StartAt::Desktop),
                    (&t.documents, StartAt::Documents),
                ]
                .into_iter()
                .enumerate()
                {
                    starts = starts.child(
                        self.choice(("start", i), label, view.new_window == value)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.view.new_window = value;
                                s.save_view(cx);
                            })),
                    );
                }
                let mut scopes = row().gap(px(4.));
                for (i, (label, value)) in [
                    (&t.scope_computer, Scope::Computer),
                    (&t.scope_folder, Scope::Folder),
                    (&t.scope_home, Scope::Home),
                ]
                .into_iter()
                .enumerate()
                {
                    scopes = scopes.child(
                        self.choice(("default-scope", i), label, view.search_scope == value)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.view.search_scope = value;
                                s.save_view(cx);
                            })),
                    );
                }
                body.child(strong().child(t.settings_title.clone()))
                    .child(div().text_color(muted).child(t.new_windows_show.clone()))
                    .child(starts)
                    .child(self.check(
                        "set-extensions",
                        &t.show_extensions,
                        view.show_extensions,
                        |v| v.show_extensions = !v.show_extensions,
                        cx,
                    ))
                    .child(self.check(
                        "set-warn-extension",
                        &t.warn_extension,
                        view.warn_extension,
                        |v| v.warn_extension = !v.warn_extension,
                        cx,
                    ))
                    .child(self.check(
                        "set-warn-empty",
                        &t.warn_empty,
                        view.warn_empty,
                        |v| v.warn_empty = !v.warn_empty,
                        cx,
                    ))
                    .child(self.check(
                        "set-purge",
                        &t.purge_trash,
                        view.purge_trash,
                        |v| v.purge_trash = !v.purge_trash,
                        cx,
                    ))
                    .child(self.check(
                        "set-folders",
                        &t.folders_first,
                        view.folders_first,
                        |v| v.folders_first = !v.folders_first,
                        cx,
                    ))
                    .child(self.check(
                        "set-tags",
                        &t.tags_in_sidebar,
                        view.tags_in_sidebar,
                        |v| v.tags_in_sidebar = !v.tags_in_sidebar,
                        cx,
                    ))
                    .child(div().text_color(muted).child(t.search_in.clone()))
                    .child(scopes)
                    .child(buttons().child(self.answer("done", &ui().done, true, None, cx)))
            }
            _ => body,
        }
    }
}
