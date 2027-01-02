//! Finder's window: sidebar, toolbar, the three views and its overlays.
use super::*;

pub(super) const FOLDER: &[u8] = include_bytes!("../../../../assets/brand/folder-symbolic.svg");
pub(super) const FILE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="black" stroke-width="1.6" fill="none" stroke-linejoin="round"><path d="M5 2h9l5 5v15H5ZM14 2v6h5M8 12h8m-8 4h6"/></svg>"#;
const HOUSE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M1 9 10 1l9 8m-16-2v11h5v-6h4v6h5V7" fill="none" stroke="black" stroke-width="1.6" stroke-linejoin="round"/></svg>"#;
const GRID:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2" y="2" width="9" height="9" rx="3"/><rect x="13" y="2" width="9" height="9" rx="3"/><rect x="2" y="13" width="9" height="9" rx="3"/><rect x="13" y="13" width="9" height="9" rx="3"/></svg>"#;
const BIN:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6m4-6v6"/></svg>"#;
const DRIVE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linejoin="round"><path d="M3 13 6 5h12l3 8v6H3ZM3 13h18M16 16h2"/></svg>"#;
const SEARCH:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="1.7" stroke-linecap="round"><circle cx="8.5" cy="8.5" r="5.2"/><path d="m12.5 12.5 4.5 4.5"/></svg>"#;
const MORE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="black"><circle cx="4" cy="10" r="1.7"/><circle cx="10" cy="10" r="1.7"/><circle cx="16" cy="10" r="1.7"/></svg>"#;
const AS_ICONS:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="1.5"><path d="M3 3h5v5H3zM12 3h5v5h-5zM3 12h5v5H3zM12 12h5v5h-5z"/></svg>"#;
const AS_LIST:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" stroke="black" stroke-width="1.5" stroke-linecap="round"><path d="M3 5h.1M3 10h.1M3 15h.1M7 5h10M7 10h10M7 15h10"/></svg>"#;
const CLOCK:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></svg>"#;
const AS_GALLERY:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="1.5"><path d="M3 2h14v11H3zM3 16h3v2H3zM8.5 16h3v2h-3zM14 16h3v2h-3z"/></svg>"#;
const AS_COLUMNS:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="1.5"><path d="M2 3h16v14H2zM7 3v14M13 3v14"/></svg>"#;

/// The picture that follows the pointer during a drag.
struct Ghost(String);
impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.))
            .py(px(4.))
            .rounded(px(7.))
            .bg(rgba(0x1075eae0))
            .text_color(white())
            .text_size(px(12.))
            .font_family("Inter")
            .child(self.0.clone())
    }
}

pub(super) fn glyph(data: &'static [u8], size: f32, color: impl Into<Hsla>) -> Svg {
    svg()
        .data(data)
        .size(px(size))
        .flex_none()
        .text_color(color)
}

impl Finder {
    pub(super) fn face(&self, item: &Item, size: f32) -> AnyElement {
        if let Some(app) = item.app.and_then(|i| self.apps.get(i)) {
            return app.face(size).into_any_element();
        }
        if self.view.thumbnails
            && size >= 32.
            && item.family() == files::Family::Image
            && item.size < 4_000_000
        {
            img(item.path.clone())
                .size(px(size))
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else if item.folder {
            glyph(FOLDER, size, rgb(0x24a4ee)).into_any_element()
        } else {
            glyph(FILE, size * 0.86, self.colors.muted).into_any_element()
        }
    }

    pub(super) fn editor(&self, field: &Field, focused: bool) -> Div {
        let (before, selected, after) = field.parts();
        let caret = div().w(px(1.5)).h(px(15.)).bg(self.colors.accent);
        let caret_first = field.caret < field.anchor;
        row()
            .px(px(4.))
            .h(px(20.))
            .rounded(px(4.))
            .border_1()
            .border_color(self.colors.accent)
            .bg(self.colors.paper)
            .text_color(self.colors.ink)
            .overflow_hidden()
            .whitespace_nowrap()
            .child(before.to_owned())
            .when(focused && caret_first, |d| {
                d.child(div().w(px(1.5)).h(px(15.)).bg(self.colors.accent))
            })
            .child(div().bg(rgba(0x1075ea50)).child(selected.to_owned()))
            .when(focused && !caret_first, |d| d.child(caret))
            .child(after.to_owned())
    }

    fn name(&self, item: &Item) -> AnyElement {
        match &self.rename {
            Some((path, field)) if *path == item.path => {
                self.editor(field, true).into_any_element()
            }
            _ => {
                let mut name = item.name.as_str();
                if !self.view.show_extensions
                    && !item.folder
                    && let Some(dot) = name.rfind('.')
                    && dot > 0
                {
                    name = &name[..dot];
                }
                row()
                    .gap(px(3.))
                    .min_w(px(0.))
                    .children(item.tags.iter().map(|tag| {
                        div()
                            .size(px(8.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(tag.color()))
                    }))
                    .child(div().truncate().child(name.to_owned()))
                    .into_any_element()
            }
        }
    }

    /// Selection, opening, context menu, dragging and dropping for one item.
    pub(super) fn interactive(
        &self,
        base: Stateful<Div>,
        i: usize,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let item = &self.items[i];
        let folder = item.folder && item.trashed.is_none();
        let path = item.path.clone();
        let paths = if self.selected.contains(&item.path) {
            self.selection()
        } else {
            vec![item.path.clone()]
        };
        let label = if paths.len() == 1 {
            item.name.clone()
        } else {
            ui().files.items.replace("{n}", &paths.len().to_string())
        };
        let movable = item.app.is_none() && item.trashed.is_none();
        let app = item.app;
        base.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                cx.stop_propagation();
                w.focus(&s.focus, cx);
                s.menu = None;
                if s.rename.as_ref().is_some_and(|r| r.0 != s.items[i].path) {
                    s.rename_commit(cx);
                }
                if e.modifiers.platform {
                    s.toggle(i, cx);
                } else if e.modifiers.shift {
                    s.extend(i, cx);
                } else if !s.selected.contains(&s.items[i].path) {
                    // Pressing an already selected item keeps the group for a drag.
                    s.select_only(i, cx);
                }
            }),
        )
        .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
            cx.stop_propagation();
            let m = e.modifiers();
            if m.platform || m.shift || s.rename.is_some() || i >= s.items.len() {
                return;
            }
            s.select_only(i, cx);
            if e.click_count() == 2 {
                s.run(Command::Open, w, cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                if !s.selected.contains(&s.items[i].path) {
                    s.select_only(i, cx);
                }
                let commands = if *s.place() == Place::Trash {
                    vec![
                        Command::PutBack,
                        Command::DeleteNow,
                        Command::Info,
                        Command::QuickLook,
                        Command::EmptyTrash,
                    ]
                } else {
                    vec![
                        Command::Open,
                        Command::MoveToTrash,
                        Command::Info,
                        Command::Rename,
                        Command::Duplicate,
                        Command::MakeAlias,
                        Command::QuickLook,
                        Command::Compress,
                        Command::Copy,
                        Command::CopyPath,
                        Command::OpenWith,
                        Command::NewFolderWithSelection,
                        Command::AddToSidebar,
                        Command::ShowOriginal,
                        Command::Tag(Tag::Red),
                        Command::Tag(Tag::Orange),
                        Command::Tag(Tag::Yellow),
                        Command::Tag(Tag::Green),
                        Command::Tag(Tag::Blue),
                        Command::Tag(Tag::Purple),
                        Command::Tag(Tag::Gray),
                    ]
                };
                s.menu = Some((e.position, commands));
                cx.notify();
            }),
        )
        .when_some(app, |d, app| {
            d.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, _, _, _| s.held_app = Some(app)),
            )
        })
        .when(movable, |d| {
            d.on_drag(Dragged(paths), move |_, _, _, cx| {
                let label = label.clone();
                cx.new(|_| Ghost(label))
            })
        })
        .when(folder, |d| {
            let accent = self.colors.selection;
            d.drag_over::<Dragged>(move |s, _, _, _| s.bg(accent))
                .on_drop(cx.listener(move |s, dragged: &Dragged, w, cx| {
                    cx.stop_propagation();
                    let copy = w.modifiers().alt;
                    s.drop_into(dragged.0.clone(), path.clone(), copy, cx);
                }))
        })
    }

    /// Width and height of one icon cell for the chosen view options.
    pub(super) fn tile(&self) -> (f32, f32) {
        let (size, gap) = (
            f32::from(self.view.icon_size),
            f32::from(self.view.grid_gap) * 14.,
        );
        let text = f32::from(self.view.text_size);
        let info = if self.view.item_info { text + 3. } else { 0. };
        if self.view.labels_right {
            (size + 150. + gap, size.max(text * 2. + info) + 12. + gap)
        } else {
            (
                size.max(84.) + 18. + gap,
                size + text * 2. + info + 24. + gap,
            )
        }
    }

    pub(super) fn icon_tile(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let item = &self.items[i];
        let selected = self.selected.contains(&item.path);
        let (width, height) = self.tile();
        let size = f32::from(self.view.icon_size);
        let text = f32::from(self.view.text_size);
        let right = self.view.labels_right;
        let info = self.view.item_info.then(|| {
            if item.folder || item.app.is_some() {
                kind(item)
            } else {
                files::size_text(item.size, &ui().decimal_mark)
            }
        });
        let label = div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .when(!right, |d| d.items_center())
            .child(
                div()
                    .max_w(px(if right { 140. } else { width - 4. }))
                    .px(px(5.))
                    .rounded(px(5.))
                    .text_size(px(text))
                    .line_height(px(text + 4.))
                    .when(selected, |d| d.bg(self.colors.accent).text_color(white()))
                    .child(self.name(item)),
            )
            .children(info.map(|info| {
                div()
                    .text_size(px(text - 1.))
                    .text_color(self.colors.accent)
                    .child(info)
            }));
        let tile = div()
            .id(("tile", i))
            .flex()
            .when(!right, |d| d.flex_col().justify_center())
            .items_center()
            .w(px(width - 4.))
            .h(px(height - 4.))
            .gap(px(5.))
            .cursor_default()
            .child(
                row()
                    .size(px(size + 8.))
                    .flex_none()
                    .justify_center()
                    .rounded(px(9.))
                    .when(selected, |d| d.bg(self.colors.selection))
                    .child(self.face(item, size)),
            )
            .child(label);
        self.interactive(tile, i, cx)
    }

    fn icon_row(&self, line: usize, cx: &Context<Self>) -> Div {
        let mut tiles = row().h(px(self.tile().1)).gap(px(4.));
        let start = line * self.columns;
        for i in start..(start + self.columns).min(self.items.len()) {
            tiles = tiles.child(self.icon_tile(i, cx));
        }
        tiles
    }

    pub(super) fn list_row(&self, i: usize, narrow: bool, cx: &Context<Self>) -> Stateful<Div> {
        let item = &self.items[i];
        let selected = self.selected.contains(&item.path);
        let muted = if selected {
            white().into()
        } else {
            self.colors.muted
        };
        let cell = |width: f32, text: String| {
            div()
                .w(px(width))
                .flex_none()
                .truncate()
                .text_color(muted)
                .child(text)
        };
        let line = row()
            .id(("entry", i))
            .h(px(22.))
            .w_full()
            .px(px(10.))
            .gap(px(8.))
            .when(selected, |d| d.bg(self.colors.accent).text_color(white()))
            .when(!selected && i % 2 == 1, |d| d.bg(self.colors.card))
            .when(!narrow && self.view.mode == Mode::List, |d| {
                let open = self.expanded.contains(&item.path);
                let path = item.path.clone();
                d.child(
                    div()
                        .id(("disclose", i))
                        .ml(px(f32::from(item.depth) * 16.))
                        .w(px(12.))
                        .flex_none()
                        .text_color(muted)
                        .child(match (item.folder && item.trashed.is_none(), open) {
                            (false, _) => "",
                            (true, false) => "›",
                            (true, true) => "⌄",
                        })
                        .when(item.folder, |d| {
                            d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    cx.stop_propagation();
                                    s.disclose(path.clone(), !open, cx)
                                }))
                        }),
                )
            })
            .child(match item.app {
                Some(_) => self.face(item, 16.),
                None => glyph(
                    if item.folder { FOLDER } else { FILE },
                    15.,
                    if selected {
                        white().into()
                    } else if item.folder {
                        rgb(0x24a4ee)
                    } else {
                        self.colors.muted
                    },
                )
                .into_any_element(),
            })
            .child(div().flex_1().min_w(px(0.)).child(self.name(item)))
            .when(!narrow && self.view.column_modified, |d| {
                d.child(cell(150., self.when(item.modified)))
            })
            .when(!narrow && self.view.column_created, |d| {
                d.child(cell(150., self.when(item.created)))
            })
            .when(!narrow && self.view.column_size, |d| {
                d.child(cell(
                    70.,
                    if item.app.is_some() || item.folder && !self.view.folder_sizes {
                        "--".into()
                    } else {
                        files::size_text(item.size, &ui().decimal_mark)
                    },
                ))
            })
            .when(!narrow && self.view.column_kind, |d| {
                d.child(cell(120., kind(item)))
            });
        self.interactive(line, i, cx)
    }

    pub(super) fn list_header(&self, narrow: bool, cx: &Context<Self>) -> Div {
        let t = &ui().files;
        let head = |id: &'static str, label: &str, sort: Sort| {
            let active = self.view.sort == sort;
            let arrow = match (active, self.view.reverse) {
                (false, _) => "",
                (true, false) => " ⌄",
                (true, true) => " ⌃",
            };
            row()
                .id(id)
                .h_full()
                .cursor_pointer()
                .when(active, |d| d.text_color(self.colors.ink))
                .child(format!("{label}{arrow}"))
                .on_click(cx.listener(move |s, _, w, cx| s.run(Command::SortBy(sort), w, cx)))
        };
        row()
            .h(px(24.))
            .flex_none()
            .px(px(10.))
            .gap(px(8.))
            .border_b_1()
            .border_color(self.colors.line)
            .text_size(px(11.))
            .text_color(self.colors.muted)
            .child(head("by-name", &t.name, Sort::Name).flex_1())
            .when(!narrow && self.view.column_modified, |d| {
                d.child(head("by-date", &t.modified, Sort::Modified).w(px(150.)))
            })
            .when(!narrow && self.view.column_created, |d| {
                d.child(head("by-created", &t.created, Sort::Created).w(px(150.)))
            })
            .when(!narrow && self.view.column_size, |d| {
                d.child(head("by-size", &t.size, Sort::Size).w(px(70.)))
            })
            .when(!narrow && self.view.column_kind, |d| {
                d.child(head("by-kind", &t.kind, Sort::Kind).w(px(120.)))
            })
    }

    fn column(
        &self,
        id: &'static str,
        items: &[Item],
        mark: Option<&Path>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let mut column = div()
            .id(id)
            .w(px(190.))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(self.colors.line);
        // A column beside the current one is for orientation and one click.
        for (i, item) in items.iter().take(500).enumerate() {
            let path = item.path.clone();
            let folder = item.folder;
            column = column.child(
                row()
                    .id((id, i))
                    .h(px(22.))
                    .px(px(10.))
                    .gap(px(7.))
                    .when(mark == Some(&item.path), |d| d.bg(self.colors.selection))
                    .child(self.face(item, 15.))
                    .child(div().flex_1().truncate().child(item.name.clone()))
                    .when(folder, |d| d.child("›"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        let parent = path.parent().map(Path::to_owned);
                        if folder && s.folder() == path.parent().and_then(Path::parent) {
                            // A folder in the third column: enter it.
                            s.go(Place::Folder(path.clone()), cx);
                        } else if let Some(parent) = parent {
                            let target = path.clone();
                            s.go(Place::Folder(parent), cx);
                            s.load(vec![target], cx);
                        }
                    })),
            );
        }
        column
    }

    fn content(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let muted = self.colors.muted;
        let pane = div().flex().flex_col().flex_1().min_h(px(0.));
        let note = |text: &str| div().p(px(20.)).text_color(muted).child(text.to_owned());
        if self.unreadable {
            return pane.child(note(&ui().unreadable));
        }
        if self.items.is_empty() && self.loading {
            return pane.child(note(&ui().loading));
        }
        if self.view.group != Group::None
            && matches!(self.view.mode, Mode::Icons | Mode::List)
            && !self.items.is_empty()
        {
            let header = (self.view.mode == Mode::List).then(|| self.list_header(narrow, cx));
            return pane.children(header).child(self.grouped(narrow, cx));
        }
        match self.view.mode {
            Mode::Gallery => pane.child(self.gallery(cx)),
            Mode::Icons => {
                if self.items.is_empty() {
                    return pane.child(note(self.empty_text()));
                }
                pane.child(
                    uniform_list(
                        "icons",
                        self.items.len().div_ceil(self.columns),
                        cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                            range.map(|i| s.icon_row(i, cx)).collect()
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .mx(px(12.))
                    .flex_1(),
                )
            }
            Mode::List => pane
                .child(self.list_header(narrow, cx))
                .when(self.items.is_empty(), |d| d.child(note(self.empty_text())))
                .child(
                    uniform_list(
                        "files",
                        self.items.len(),
                        cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                            range.map(|i| s.list_row(i, narrow, cx)).collect()
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .w_full()
                    .flex_1(),
                ),
            Mode::Columns => {
                let mut columns = row().flex_1().min_h(px(0.)).items_start();
                if !self.parents.is_empty() {
                    columns =
                        columns.child(self.column("parent", &self.parents, self.folder(), cx));
                }
                columns = columns.child(
                    div()
                        .w(px(210.))
                        .flex_none()
                        .h_full()
                        .flex()
                        .flex_col()
                        .border_r_1()
                        .border_color(self.colors.line)
                        .child(
                            uniform_list(
                                "current-column",
                                self.items.len(),
                                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                                    range.map(|i| s.list_row(i, true, cx)).collect()
                                }),
                            )
                            .track_scroll(&self.scroll)
                            .w_full()
                            .flex_1(),
                        ),
                );
                if let Some((_, items)) = &self.peek {
                    columns = columns.child(self.column("peek", items, None, cx));
                } else if let [item] = self.chosen().as_slice() {
                    columns = columns.child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(8.))
                            .child(self.face(item, 88.))
                            .child(strong().child(item.name.clone()))
                            .child(div().text_color(muted).child(kind(item)))
                            .child(div().text_color(muted).child(date(item.modified))),
                    );
                }
                pane.child(columns)
            }
        }
    }

    fn empty_text(&self) -> &str {
        if self.searching_for_something() {
            &ui().no_results
        } else {
            &ui().empty_folder
        }
    }

    fn side_row(
        &self,
        id: impl Into<ElementId>,
        icon: &'static [u8],
        label: String,
        place: Place,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let current = *self.place() == place;
        let target = match &place {
            Place::Folder(path) => Some(path.clone()),
            _ => None,
        };
        let trash = place == Place::Trash;
        let hover = self.colors.selection;
        row()
            .id(id)
            .mx(px(10.))
            .px(px(9.))
            .gap(px(8.))
            .h(px(28.))
            .flex_none()
            .rounded(px(7.))
            .when(current, |d| d.bg(self.colors.selection))
            .child(glyph(icon, 16., self.colors.accent))
            .child(div().truncate().child(label))
            .on_click(cx.listener(move |s, _, _, cx| s.go(place.clone(), cx)))
            .when_some(target, |d, path| {
                d.drag_over::<Dragged>(move |s, _, _, _| s.bg(hover))
                    .on_drop(cx.listener(move |s, dragged: &Dragged, w, cx| {
                        let copy = w.modifiers().alt;
                        s.drop_into(dragged.0.clone(), path.clone(), copy, cx);
                    }))
            })
            .when(trash, |d| {
                d.drag_over::<Dragged>(move |s, _, _, _| s.bg(hover))
                    .on_drop(cx.listener(|s, dragged: &Dragged, _, cx| {
                        s.trash_paths(dragged.0.clone(), cx)
                    }))
            })
    }

    fn sidebar(&self, w: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let heading = |text: &str| {
            strong()
                .text_color(self.colors.muted)
                .text_size(px(11.))
                .mx(px(18.))
                .mt(px(10.))
                .mb(px(3.))
                .child(text.to_owned())
        };
        let mut side = div()
            .id("sidebar")
            .h_full()
            .w(px(SIDEBAR))
            .flex_none()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .rounded_l(px(17.))
            .bg(self.colors.side)
            .child(chrome::lights(w, None).flex_none())
            .child(heading(&ui().favorites))
            .child(self.side_row(
                "recents",
                CLOCK,
                ui().files.recents.clone(),
                Place::Recents,
                cx,
            ))
            .child(self.side_row(
                "applications",
                GRID,
                ui().applications.clone(),
                Place::Applications,
                cx,
            ));
        for (i, path) in self.folders.iter().enumerate() {
            side = side.child(self.side_row(
                ("folder", i),
                FOLDER,
                self.folder_name(path),
                Place::Folder(path.clone()),
                cx,
            ));
        }
        for (i, path) in self.view.favorites.iter().enumerate() {
            side = side.child(
                self.side_row(
                    ("favorite", i),
                    FOLDER,
                    self.folder_name(path),
                    Place::Folder(path.clone()),
                    cx,
                )
                .child(div().flex_1())
                .child(
                    div()
                        .id(("unpin", i))
                        .text_color(self.colors.muted)
                        .child("×")
                        .on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.view.favorites.remove(i);
                            s.save_view(cx);
                        })),
                ),
            );
        }
        side = side.child(self.side_row(
            "home",
            HOUSE,
            ui().home.clone(),
            Place::Folder(self.home.clone()),
            cx,
        ));
        side = side
            .child(heading(&ui().files.locations))
            .child(self.side_row(
                "computer",
                DRIVE,
                ui().computer.clone(),
                Place::Folder("/".into()),
                cx,
            ));
        for (i, path) in self.volumes.iter().enumerate() {
            side = side.child(self.side_row(
                ("volume", i),
                DRIVE,
                self.folder_name(path),
                Place::Folder(path.clone()),
                cx,
            ));
        }
        side = side.child(self.side_row("trash", BIN, ui().files.trash.clone(), Place::Trash, cx));
        if self.view.tags_in_sidebar {
            side = side.child(heading(&ui().files.tags));
            for tag in Tag::ALL {
                let place = Place::Tag(tag);
                side = side.child(
                    row()
                        .id(("tag", tag as usize))
                        .mx(px(10.))
                        .px(px(12.))
                        .gap(px(11.))
                        .h(px(24.))
                        .flex_none()
                        .rounded(px(7.))
                        .when(*self.place() == place, |d| d.bg(self.colors.selection))
                        .child(div().size(px(10.)).rounded_full().bg(rgb(tag.color())))
                        .child(tag_name(tag))
                        .on_click(cx.listener(move |s, _, _, cx| s.go(place.clone(), cx))),
                );
            }
        }
        if !self.view.saved.is_empty() {
            side = side.child(heading(&ui().files.saved_searches));
        }
        for (i, saved) in self.view.saved.iter().enumerate() {
            side = side.child(
                row()
                    .id(("saved", i))
                    .mx(px(10.))
                    .px(px(9.))
                    .gap(px(8.))
                    .h(px(28.))
                    .flex_none()
                    .child(div().flex_1().truncate().child(saved.name.clone()))
                    .child(
                        div()
                            .id(("forget", i))
                            .text_color(self.colors.muted)
                            .child("×")
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.view.saved.remove(i);
                                s.save_view(cx);
                            })),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.open_saved(i, cx))),
            );
        }
        side
    }

    fn toolbar(&self, w: &Window, narrow: bool, cx: &Context<Self>) -> Div {
        let button = |id: &'static str, command: Command| {
            row()
                .id(id)
                .w(px(34.))
                .h(px(28.))
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.bg(self.colors.selection))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |s, _, w, cx| s.run(command, w, cx)))
        };
        let mode = |id: &'static str, icon: &'static [u8], mode: Mode| {
            button(id, Command::View(mode))
                .when(self.view.mode == mode, |d| d.bg(self.colors.selection))
                .child(glyph(icon, 16., self.colors.ink))
        };
        let search = match &self.search {
            Some(field) => {
                self.editor(field, self.searching)
                    .w(px(if narrow { 110. } else { 170. }))
            }
            None => chrome::capsule()
                .w(px(36.))
                .child(glyph(SEARCH, 16., self.colors.ink)),
        };
        row()
            .h(px(52.))
            .flex_none()
            .border_b_1()
            .border_color(self.colors.line)
            .px(px(12.))
            .gap(px(6.))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
            .when(!self.view.sidebar, |d| d.child(chrome::lights(w, None)))
            // As on a Mac, related buttons share one capsule.
            .child(
                chrome::capsule()
                    .px(px(2.))
                    .child(
                        button("back", Command::Back)
                            .child(chrome::arrow(false, self.enabled(Command::Back))),
                    )
                    .child(
                        button("forward", Command::Forward)
                            .child(chrome::arrow(true, self.enabled(Command::Forward))),
                    ),
            )
            .child(
                strong()
                    .ml(px(6.))
                    .text_size(px(15.))
                    .flex_1()
                    .truncate()
                    .child(self.title(self.place())),
            )
            .child(
                chrome::capsule()
                    .px(px(3.))
                    .child(mode("as-icons", AS_ICONS, Mode::Icons))
                    .child(mode("as-list", AS_LIST, Mode::List))
                    .child(mode("as-columns", AS_COLUMNS, Mode::Columns))
                    .child(mode("as-gallery", AS_GALLERY, Mode::Gallery)),
            )
            .child(
                chrome::capsule().px(px(2.)).child(
                    button("arrange", Command::ViewOptions)
                        .when(self.options, |d| d.bg(self.colors.selection))
                        .child(glyph(MORE, 16., self.colors.ink)),
                ),
            )
            .when(*self.place() == Place::Trash, |d| {
                d.child(
                    chrome::capsule()
                        .id("empty")
                        .px(px(10.))
                        .h(px(28.))
                        .cursor_pointer()
                        .child(ui().files.empty_trash.clone())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|s, _, w, cx| s.run(Command::EmptyTrash, w, cx))),
                )
            })
            .child(
                div()
                    .id("search")
                    .ml(px(4.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|s, _, w, cx| s.run(Command::Find, w, cx)))
                    .child(search),
            )
    }

    fn tab_bar(&self, cx: &Context<Self>) -> Div {
        let mut bar = row()
            .h(px(28.))
            .flex_none()
            .border_b_1()
            .border_color(self.colors.line)
            .bg(self.colors.card);
        for (i, tab) in self.tabs.iter().enumerate() {
            bar = bar.child(
                row()
                    .id(("tab", i))
                    .flex_1()
                    .h_full()
                    .px(px(8.))
                    .gap(px(6.))
                    .border_r_1()
                    .border_color(self.colors.line)
                    .when(i == self.tab, |d| d.bg(self.colors.paper))
                    .child(
                        div()
                            .id(("close-tab", i))
                            .px(px(3.))
                            .text_color(self.colors.muted)
                            .child("×")
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.close_tab(i, cx)
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_center()
                            .child(self.title(&tab.place)),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.switch_tab(i, cx)))
                    // A secondary click moves the tab to its own window.
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |s, _, w, cx| {
                            cx.stop_propagation();
                            s.switch_tab(i, cx);
                            s.run(Command::MoveTabToWindow, w, cx);
                        }),
                    ),
            );
        }
        bar.child(
            row()
                .id("new-tab")
                .w(px(28.))
                .h_full()
                .justify_center()
                .child("+")
                .on_click(cx.listener(|s, _, w, cx| s.run(Command::NewTab, w, cx))),
        )
    }

    fn path_bar(&self, dir: &Path, cx: &Context<Self>) -> Div {
        let mut parts: Vec<&Path> = dir.ancestors().collect();
        parts.reverse();
        let mut bar = row()
            .h(px(24.))
            .flex_none()
            .px(px(12.))
            .gap(px(5.))
            .overflow_hidden()
            .border_t_1()
            .border_color(self.colors.line)
            .text_size(px(11.));
        for (i, part) in parts.into_iter().enumerate() {
            if i > 0 {
                bar = bar.child(div().text_color(self.colors.muted).child("›"));
            }
            let path = part.to_owned();
            bar = bar.child(
                div()
                    .id(("path", i))
                    .cursor_pointer()
                    .child(self.folder_name(part))
                    .on_click(
                        cx.listener(move |s, _, _, cx| s.go(Place::Folder(path.clone()), cx)),
                    ),
            );
        }
        bar
    }

    fn status(&self, cx: &Context<Self>) -> Div {
        let t = &ui().files;
        let count = self.items.len();
        let mut text = if self.selected.is_empty() {
            if count == 1 {
                t.one_item.clone()
            } else {
                t.items.replace("{n}", &count.to_string())
            }
        } else {
            t.selected
                .replace("{s}", &self.selected.len().to_string())
                .replace("{n}", &count.to_string())
        };
        if let Some(free) = self.free {
            text.push_str(", ");
            text.push_str(
                &t.available
                    .replace("{size}", &files::size_text(free, &ui().decimal_mark)),
            );
        }
        if self.busy {
            text = t.working.clone();
        }
        let running = self.progress.as_ref().map(|p| {
            let total = p.total.load(Relaxed);
            if total > 0 {
                let percent = (p.done.load(Relaxed) * 100 / total).min(100);
                text = format!("{} {percent}%", t.working);
            }
            p.clone()
        });
        if let Some(error) = &self.error {
            text = error.clone();
        }
        row()
            .h(px(24.))
            .flex_none()
            .justify_center()
            .border_t_1()
            .border_color(self.colors.line)
            .text_size(px(11.))
            .text_color(if self.error.is_some() {
                rgb(0xd70015)
            } else {
                self.colors.muted
            })
            .child(div().truncate().child(text))
            .children(running.map(|progress| {
                div()
                    .id("stop-transfer")
                    .ml(px(8.))
                    .child(t.stop.clone())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        progress.stop.store(true, Relaxed);
                        cx.notify();
                    }))
            }))
    }

    fn context_menu(
        &self,
        at: Point<Pixels>,
        commands: &[Command],
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let t = &ui().files;
        let label = |c: Command| match c {
            Command::Open => t.open.clone(),
            Command::QuickLook => ui().quick_look.clone(),
            Command::Info => t.get_info.clone(),
            Command::NewFolder => t.new_folder.clone(),
            Command::Rename if self.selected.len() > 1 => t
                .rename_many
                .replace("{n}", &self.selected.len().to_string()),
            Command::Rename => t.rename.clone(),
            Command::MakeAlias => t.make_alias.clone(),
            Command::Compress => t.compress.clone(),
            Command::CopyPath => t.copy_path.clone(),
            Command::OpenWith => t.open_with.clone(),
            Command::NewFolderWithSelection => t.folder_with_selection.clone(),
            Command::AddToSidebar => t.add_to_sidebar.clone(),
            Command::ShowOriginal => t.show_original.clone(),
            Command::NewSmartFolder => t.new_smart_folder.clone(),
            Command::Tag(tag) => tag_name(tag).to_owned(),
            Command::Duplicate => t.duplicate.clone(),
            Command::MoveToTrash => t.move_to_trash.clone(),
            Command::PutBack => t.put_back.clone(),
            Command::DeleteNow => t.delete_now.clone(),
            Command::EmptyTrash => t.empty_trash.clone(),
            Command::Copy => ui().copy.clone(),
            Command::Paste => ui().paste.clone(),
            Command::SelectAll => ui().select_all.clone(),
            Command::ToggleHidden => t.show_hidden.clone(),
            Command::TogglePathBar => t.path_bar.clone(),
            Command::ToggleStatusBar => t.status_bar.clone(),
            Command::ToggleSidebar => t.show_sidebar.clone(),
            Command::TogglePreview => t.preview_pane.clone(),
            Command::ViewOptions => t.view_options.clone(),
            Command::SortBy(Sort::Name) => t.sort_name.clone(),
            Command::SortBy(Sort::Modified) => t.sort_date.clone(),
            Command::SortBy(Sort::Size) => t.sort_size.clone(),
            Command::SortBy(Sort::Kind) => t.sort_kind.clone(),
            _ => String::new(),
        };
        // Entries that cannot apply are left out, except the ones people expect.
        let commands: Vec<Command> = commands
            .iter()
            .copied()
            .filter(|&c| {
                !matches!(
                    c,
                    Command::ShowOriginal | Command::OpenWith | Command::AddToSidebar
                ) || self.enabled(c)
            })
            .collect();
        // Tags sit in one row of dots, like the reference.
        let (tags, commands): (Vec<Command>, Vec<Command>) = commands
            .into_iter()
            .partition(|c| matches!(c, Command::Tag(_)));
        let mut menu = div()
            .id("context")
            .occlude()
            .w(px(260.))
            .max_h(px(430.))
            .overflow_y_scroll()
            .p(px(5.))
            .rounded(px(10.))
            .border_1()
            .border_color(self.colors.line)
            .bg(self.colors.paper)
            .shadow_lg()
            .font_family("Inter")
            .text_size(px(13.))
            .text_color(self.colors.ink)
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                s.menu = None;
                cx.notify();
            }));
        for (i, command) in commands.into_iter().enumerate() {
            let enabled = self.enabled(command);
            let checked = match command {
                Command::SortBy(s) => self.view.sort == s,
                Command::ToggleHidden => self.view.hidden,
                Command::TogglePathBar => self.view.path_bar,
                _ => false,
            };
            let accent = self.colors.accent;
            menu = menu.child(
                row()
                    .id(("command", i))
                    .h(px(24.))
                    .px(px(8.))
                    .gap(px(6.))
                    .rounded(px(6.))
                    .when(!enabled, |d| d.text_color(self.colors.muted).opacity(0.5))
                    .when(enabled, |d| {
                        d.hover(move |s| s.bg(accent).text_color(white()))
                    })
                    .child(div().w(px(12.)).child(if checked { "✓" } else { "" }))
                    .child(div().flex_1().child(label(command)))
                    .child(div().text_size(px(11.)).child(command.label()))
                    .on_click(cx.listener(move |s, _, w, cx| s.run(command, w, cx))),
            );
        }
        if !tags.is_empty() {
            let mut dots = row().h(px(28.)).px(px(26.)).gap(px(8.));
            for command in tags {
                let Command::Tag(tag) = command else { continue };
                dots = dots.child(
                    div()
                        .id(("tag-dot", tag as usize))
                        .size(px(14.))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(rgb(tag.color()))
                        .on_click(cx.listener(move |s, _, w, cx| s.run(command, w, cx))),
                );
            }
            menu = menu.child(dots);
        }
        deferred(anchored().position(at).snap_to_window().child(menu))
    }

    fn sheet_view(&self, sheet: &Sheet, cx: &Context<Self>) -> Div {
        let t = &ui().files;
        let button = |id: &'static str, label: &str, strong_one: bool, choice: Option<usize>| {
            row()
                .id(id)
                .h(px(28.))
                .px(px(14.))
                .rounded(px(7.))
                .border_1()
                .border_color(self.colors.line)
                .cursor_pointer()
                .when(strong_one, |d| d.bg(self.colors.accent).text_color(white()))
                .child(label.to_owned())
                .on_click(cx.listener(move |s, _, _, cx| {
                    match choice {
                        Some(choice) => s.confirm(choice, cx),
                        None => s.sheet = None,
                    }
                    cx.notify();
                }))
        };
        let cancel = || button("cancel", &ui().net_cancel, false, None);
        let mut body = div()
            .w(px(380.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(self.colors.line)
            .bg(self.colors.paper)
            .shadow_lg();
        let buttons = row().justify_end().gap(px(8.));
        body = match sheet {
            Sheet::Conflict {
                dir, pending, all, ..
            } => {
                let name = pending[0].file_name().unwrap_or_default();
                let all = *all;
                let folders = pending[0].is_dir() && dir.join(name).is_dir();
                let toggle = (pending.len() > 1).then(|| {
                    let mark = if all { "☑" } else { "☐" };
                    div()
                        .id("apply-to-all")
                        .child(format!("{mark} {}", t.apply_to_all))
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(Sheet::Conflict { all, .. }) = &mut s.sheet {
                                *all = !*all;
                                cx.notify();
                            }
                        }))
                });
                body.child(strong().child(t.conflict.replace("{name}", &name.to_string_lossy())))
                    .children(toggle)
                    .child(
                        buttons
                            .child(cancel())
                            .child(button("skip", &t.skip, false, Some(3)))
                            .children(folders.then(|| button("merge", &t.merge, false, Some(4))))
                            .child(button("replace", &t.replace, false, Some(2)))
                            .child(button("keep-both", &t.keep_both, true, Some(1))),
                    )
            }
            Sheet::Delete(_) | Sheet::DeletePaths(_) | Sheet::Empty => {
                let (title, action) = match sheet {
                    Sheet::Empty => (&t.ask_empty, &t.empty_trash),
                    _ => (&t.ask_delete, &t.delete),
                };
                body.child(strong().child(title.clone()))
                    .child(
                        div()
                            .text_color(self.colors.muted)
                            .child(t.permanent.clone()),
                    )
                    .child(
                        buttons
                            .child(cancel())
                            .child(button("destroy", action, true, Some(1))),
                    )
            }
            Sheet::Connect(field) => body
                .child(strong().child(t.connect_server.clone()))
                .child(self.editor(field, true))
                .child(
                    buttons
                        .child(cancel())
                        .child(button("connect", &t.connect, true, Some(1))),
                ),
            Sheet::GoTo(field) => body
                .child(strong().child(t.go_to_folder.clone()))
                .child(self.editor(field, true))
                .children(self.view.recent.iter().enumerate().map(|(i, dir)| {
                    let dir = dir.clone();
                    div()
                        .id(("recent-folder", i))
                        .cursor_pointer()
                        .truncate()
                        .text_color(self.colors.muted)
                        .child(dir.display().to_string())
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.sheet = None;
                            s.go(Place::Folder(dir.clone()), cx);
                        }))
                }))
                .child(
                    buttons
                        .child(cancel())
                        .child(button("go", &t.go, true, Some(1))),
                ),
            Sheet::Batch { .. }
            | Sheet::SaveSearch { .. }
            | Sheet::Extension { .. }
            | Sheet::OpenWith { .. }
            | Sheet::Settings => return overlay().child(self.more_sheets(body, sheet, cx)),
            Sheet::Info {
                item,
                bytes,
                mode,
                comment,
                ..
            } => {
                let line = |label: &str, value: String| {
                    row()
                        .items_start()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(90.))
                                .flex_none()
                                .text_color(self.colors.muted)
                                .child(label.to_owned()),
                        )
                        .child(div().flex_1().min_w(px(0.)).child(value))
                };
                let original = item.trashed.as_ref().map(|r| r.original.clone());
                let place = original.as_ref().unwrap_or(&item.path);
                body.child(strong().child(item.name.clone()))
                    .child(line(&t.kind, kind(item)))
                    .child(line(
                        &t.size,
                        bytes.map_or_else(
                            || ui().loading.clone(),
                            |b| files::size_text(b, &ui().decimal_mark),
                        ),
                    ))
                    .child(line(
                        &t.place,
                        place.parent().unwrap_or(place).display().to_string(),
                    ))
                    .child(line(&t.modified, date(item.modified)))
                    .child(if item.trashed.is_some() {
                        line(&t.permissions, permissions(*mode))
                    } else {
                        line(&t.permissions, String::new())
                            .child(self.permission_toggles(*mode, cx))
                    })
                    .child(strong().child(t.comments.clone()))
                    .child(self.editor(comment, true))
                    .child(
                        buttons
                            .child(cancel())
                            .child(button("done", &ui().done, true, Some(1))),
                    )
            }
            Sheet::Summary { count, bytes } => body
                .child(strong().child(t.items.replace("{n}", &count.to_string())))
                .child(format!(
                    "{}: {}",
                    t.size,
                    bytes.map_or_else(
                        || ui().loading.clone(),
                        |b| files::size_text(b, &ui().decimal_mark),
                    )
                ))
                .child(buttons.child(button("done", &ui().done, true, None))),
        };
        overlay().child(body)
    }

    /// Read, write and execute for the owner, the group and everyone else.
    fn permission_toggles(&self, mode: u32, cx: &Context<Self>) -> Div {
        let t = &ui().files;
        let names = [&t.owner, &t.group_users, &t.everyone];
        div().flex().flex_col().children((0..3).map(|who| {
            row()
                .gap(px(6.))
                .child(div().w(px(80.)).child(names[who].clone()))
                .children((0..3).map(|what| {
                    let bit = 0o400 >> (who * 3 + what);
                    let on = mode & bit != 0;
                    div()
                        .id((OWNERS[who], what))
                        .w(px(20.))
                        .cursor_pointer()
                        .child(if on { ["r", "w", "x"][what] } else { "-" })
                        .on_click(cx.listener(move |s, _, _, cx| s.toggle_permission(bit, cx)))
                }))
        }))
    }

    fn toggle_permission(&mut self, bit: u32, cx: &mut Context<Self>) {
        use std::os::unix::fs::PermissionsExt;
        let Some(Sheet::Info { item, mode, .. }) = &mut self.sheet else {
            return;
        };
        let wanted = (*mode ^ bit) & 0o7777;
        match std::fs::set_permissions(&item.path, std::fs::Permissions::from_mode(wanted)) {
            Ok(()) => *mode ^= bit,
            Err(e) => self.error = Some(format!("{}: {e}", ui().files.failed)),
        }
        cx.notify();
    }

    fn quick_look(&self, preview: &Preview, cx: &Context<Self>) -> Div {
        let name = self
            .chosen()
            .first()
            .map(|i| i.name.clone())
            .unwrap_or_default();
        let content = match preview {
            Preview::Loading => div().child(ui().loading.clone()),
            Preview::Image(path) => div().size_full().child(
                img(path.clone())
                    .size_full()
                    .object_fit(ObjectFit::ScaleDown),
            ),
            Preview::Pdf(viewer) => div().size_full().child(viewer.clone()),
            Preview::Pages(pages) => div().size_full().child(
                div()
                    .id("pages")
                    .size_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .children(pages.iter().map(|page| {
                        img(page.clone())
                            .w_full()
                            .flex_none()
                            .object_fit(ObjectFit::ScaleDown)
                    })),
            ),
            Preview::Text(text) => div().size_full().child(text.clone()),
            Preview::Details(text) => {
                let mut lines = div().flex().flex_col().items_center().gap(px(6.));
                if let Some(item) = self.chosen().first() {
                    lines = lines.child(self.face(item, 96.));
                }
                for line in text.lines() {
                    lines = lines.child(div().child(line.to_owned()));
                }
                lines
            }
        };
        overlay().bg(rgba(0x00000000)).child(
            div()
                .w(px(520.))
                .h(px(400.))
                .flex()
                .flex_col()
                .rounded(px(14.))
                .border_1()
                .border_color(self.colors.line)
                .bg(self.colors.paper)
                .shadow(vec![
                    BoxShadow::new(px(0.), px(14.), rgba(0x00000055).into()).blur_radius(px(40.)),
                ])
                .child(
                    row()
                        .h(px(44.))
                        .flex_none()
                        .px(px(10.))
                        .gap(px(10.))
                        .child(
                            chrome::capsule()
                                .id("close-look")
                                .w(px(28.))
                                .h(px(28.))
                                .cursor_pointer()
                                .child("✕")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.preview = None;
                                    cx.notify()
                                })),
                        )
                        .child(strong().flex_1().truncate().child(name))
                        .child(
                            chrome::capsule()
                                .id("open-look")
                                .px(px(12.))
                                .h(px(28.))
                                .cursor_pointer()
                                .child(ui().files.open.clone())
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.preview = None;
                                    s.run(Command::Open, w, cx)
                                })),
                        ),
                )
                .child(
                    row()
                        .id("look-body")
                        .flex_1()
                        .min_h(px(0.))
                        .p(px(16.))
                        .justify_center()
                        .items_start()
                        .overflow_y_scroll()
                        .child(content),
                ),
        )
    }
}

fn overlay() -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x00000030))
}

const OWNERS: [&str; 3] = ["owner", "group", "others"];

fn permissions(mode: u32) -> String {
    (0..9)
        .map(|i| {
            if mode & (0o400 >> i) != 0 {
                ['r', 'w', 'x'][i % 3]
            } else {
                '-'
            }
        })
        .collect()
}

impl Render for Finder {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.colors = self.prefs.colors(w);
        let colors = self.colors;
        let side = if self.view.sidebar { SIDEBAR } else { 0. };
        let pane_width = if self.view.preview_pane { 240. } else { 0. };
        let width = f32::from(w.viewport_size().width) - side - pane_width;
        self.columns = (((width - 24.) / (self.tile().0 + 4.)) as usize).max(1);
        let narrow = width < 560.;
        let mut pane = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .rounded_r(px(17.))
            .bg(colors.paper)
            .when(self.view.toolbar, |d| d.child(self.toolbar(w, narrow, cx)));
        if self.search.is_some() {
            pane = pane.child(self.search_bar(cx));
        }
        if self.tabs.len() > 1 || self.view.tab_bar {
            pane = pane.child(self.tab_bar(cx));
        }
        // The background clears the selection, offers folder actions and takes drops.
        let here = self.folder().map(Path::to_owned);
        let content = self.content(narrow, cx);
        let content = content
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.rename_commit(cx);
                    s.searching = false;
                    s.selected.clear();
                    s.cursor = None;
                    s.peek = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                    s.selected.clear();
                    s.cursor = None;
                    let commands = if *s.place() == Place::Trash {
                        vec![Command::EmptyTrash, Command::SelectAll]
                    } else {
                        vec![
                            Command::NewFolder,
                            Command::NewSmartFolder,
                            Command::Paste,
                            Command::SelectAll,
                            Command::SortBy(Sort::Name),
                            Command::SortBy(Sort::Modified),
                            Command::SortBy(Sort::Size),
                            Command::SortBy(Sort::Kind),
                            Command::ToggleHidden,
                            Command::TogglePathBar,
                        ]
                    };
                    s.menu = Some((e.position, commands));
                    cx.notify();
                }),
            )
            .when_some(here.clone(), |d, dir| {
                d.on_drop(cx.listener(move |s, dragged: &Dragged, w, cx| {
                    let copy = w.modifiers().alt;
                    s.drop_into(dragged.0.clone(), dir.clone(), copy, cx);
                }))
            });
        pane = if self.view.preview_pane {
            pane.child(
                row()
                    .flex_1()
                    .min_h(px(0.))
                    .items_start()
                    .child(content.h_full().min_w(px(0.)))
                    .child(self.preview_column(cx)),
            )
        } else {
            pane.child(content)
        };
        if self.view.path_bar
            && let Some(dir) = &here
        {
            pane = pane.child(self.path_bar(dir, cx));
        }
        if self.view.status_bar || self.busy || self.error.is_some() {
            pane = pane.child(self.status(cx));
        }
        let mut root = base()
            .relative()
            .size_full()
            .text_color(colors.ink)
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, _| {
                    if let Some(app) = s.held_app.take().and_then(|i| s.apps.get(i)) {
                        drop_outside(&app.id, &app.file);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.held_app = None),
            )
            .flex()
            .rounded(px(17.))
            .overflow_hidden()
            .when(self.view.sidebar, |d| d.child(self.sidebar(w, cx)))
            .child(pane);
        if self.options {
            root = root.child(self.view_options(cx));
        }
        if let Some(preview) = &self.preview {
            root = root.child(self.quick_look(preview, cx));
        }
        if let Some(sheet) = &self.sheet {
            root = root.child(self.sheet_view(sheet, cx));
        }
        if let Some((at, commands)) = &self.menu {
            root = root.child(self.context_menu(*at, commands, cx));
        }
        root
    }
}
