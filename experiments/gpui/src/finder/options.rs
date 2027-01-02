//! Search criteria, View Options, groups, the gallery and the preview column.
use super::*;
use files::{Age, Family, Match, Scope, SizeRange};

fn family_name(family: Family) -> &'static str {
    let t = &ui().files;
    match family {
        Family::Application => &t.application,
        Family::Folder => &t.folders,
        Family::Image => &t.images,
        Family::Pdf => &t.pdfs,
        Family::Audio => &t.audios,
        Family::Video => &t.videos_kind,
        Family::Archive => &t.archives,
        Family::Text => &t.texts,
        Family::Document => &t.documents_kind,
    }
}
fn age_name(age: Age) -> &'static str {
    let t = &ui().files;
    match age {
        Age::Today => &t.today,
        Age::Yesterday => &t.yesterday,
        Age::Week => &t.week,
        Age::Month => &t.month,
        Age::Year => &t.year,
        Age::Older => &t.older,
    }
}
fn size_name(range: SizeRange) -> &'static str {
    let t = &ui().files;
    match range {
        SizeRange::Empty => &t.size_empty,
        SizeRange::Small => &t.size_small,
        SizeRange::Medium => &t.size_medium,
        SizeRange::Large => &t.size_large,
        SizeRange::Huge => &t.size_huge,
    }
}
fn filter_name(filter: Filter) -> String {
    let t = &ui().files;
    match filter {
        Filter::Kind(f) => format!("{}: {}", t.kind, family_name(f)),
        Filter::Modified(a) => format!("{}: {}", t.modified, age_name(a)),
        Filter::Created(a) => format!("{}: {}", t.created, age_name(a)),
        Filter::Size(s) => format!("{}: {}", t.size, size_name(s)),
        Filter::Tag(tag) => format!("{}: {}", t.tag, tag_name(tag)),
    }
}

/// The values each kind of criterion cycles through.
fn next(filter: Filter) -> Filter {
    fn after<T: Copy + PartialEq>(all: &[T], now: T) -> T {
        let i = all.iter().position(|&v| v == now).unwrap_or(0);
        all[(i + 1) % all.len()]
    }
    const KINDS: [Family; 8] = [
        Family::Document,
        Family::Folder,
        Family::Image,
        Family::Pdf,
        Family::Audio,
        Family::Video,
        Family::Archive,
        Family::Text,
    ];
    const AGES: [Age; 6] = [
        Age::Today,
        Age::Yesterday,
        Age::Week,
        Age::Month,
        Age::Year,
        Age::Older,
    ];
    const SIZES: [SizeRange; 5] = [
        SizeRange::Empty,
        SizeRange::Small,
        SizeRange::Medium,
        SizeRange::Large,
        SizeRange::Huge,
    ];
    match filter {
        Filter::Kind(v) => Filter::Kind(after(&KINDS, v)),
        Filter::Modified(v) => Filter::Modified(after(&AGES, v)),
        Filter::Created(v) => Filter::Created(after(&AGES, v)),
        Filter::Size(v) => Filter::Size(after(&SIZES, v)),
        Filter::Tag(v) => Filter::Tag(after(&Tag::ALL, v)),
    }
}

impl Finder {
    /// A date as the view options ask: "Today 4:10 PM" or the full date.
    pub(super) fn when(&self, time: Option<SystemTime>) -> String {
        if self.view.relative_dates
            && let Some(at) = time
        {
            let clock: chrono::DateTime<chrono::Local> = at.into();
            let clock = clock.format(&ui().clock_format);
            if files::age_of(time, Age::Today) {
                return format!("{} {clock}", ui().files.today);
            }
            if files::age_of(time, Age::Yesterday) {
                return format!("{} {clock}", ui().files.yesterday);
            }
        }
        date(time)
    }

    fn chip(&self, id: impl Into<ElementId>, label: String, on: bool) -> Stateful<Div> {
        row()
            .id(id)
            .h(px(22.))
            .px(px(8.))
            .flex_none()
            .rounded(px(6.))
            .cursor_pointer()
            .text_size(px(12.))
            .when(on, |d| d.bg(self.colors.selection))
            .hover(|s| s.bg(self.colors.selection))
            .child(label)
    }

    fn change_query(&mut self, change: impl FnOnce(&mut Query), cx: &mut Context<Self>) {
        change(&mut self.query);
        self.load(vec![], cx);
    }

    /// Where to look, how to match and the criteria in use.
    pub(super) fn search_bar(&self, cx: &Context<Self>) -> Div {
        let t = &ui().files;
        let line = || {
            row()
                .gap(px(4.))
                .px(px(12.))
                .min_h(px(28.))
                .flex_wrap()
                .border_b_1()
                .border_color(self.colors.line)
        };
        let mut scope = line();
        if self.folder().is_some() {
            for (id, label, value) in [
                ("scope-folder", &t.scope_folder, Scope::Folder),
                ("scope-home", &t.scope_home, Scope::Home),
                ("scope-computer", &t.scope_computer, Scope::Computer),
            ] {
                scope = scope.child(
                    self.chip(id, label.clone(), self.query.scope == value)
                        .on_click(
                            cx.listener(move |s, _, _, cx| s.change_query(|q| q.scope = value, cx)),
                        ),
                );
            }
        }
        let matching = match self.query.matching {
            Match::Contains => (&t.contains, Match::Begins),
            Match::Begins => (&t.begins, Match::Ends),
            Match::Ends => (&t.ends, Match::Is),
            Match::Is => (&t.is, Match::Contains),
        };
        let (label, following) = (matching.0.clone(), matching.1);
        scope = scope
            .child(div().w(px(10.)))
            .child(self.chip("matching", label, false).on_click(
                cx.listener(move |s, _, _, cx| s.change_query(|q| q.matching = following, cx)),
            ))
            .child(
                self.chip(
                    "contents",
                    if self.query.contents {
                        t.by_contents.clone()
                    } else {
                        t.by_name.clone()
                    },
                    self.query.contents,
                )
                .on_click(
                    cx.listener(|s, _, _, cx| s.change_query(|q| q.contents = !q.contents, cx)),
                ),
            );
        let mut criteria = line();
        for (i, &filter) in self.query.filters.iter().enumerate() {
            criteria = criteria.child(
                self.chip(("filter", i), filter_name(filter), true)
                    .gap(px(6.))
                    // A click steps through the values.
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.change_query(|q| q.filters[i] = next(filter), cx)
                    }))
                    .child(
                        div()
                            .id(("drop-filter", i))
                            .child("×")
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.change_query(
                                    |q| {
                                        q.filters.remove(i);
                                    },
                                    cx,
                                )
                            })),
                    ),
            );
        }
        criteria = criteria.child(
            div()
                .text_size(px(12.))
                .text_color(self.colors.muted)
                .child(t.add_filter.clone()),
        );
        for (id, label, filter) in [
            ("add-kind", &t.kind, Filter::Kind(Family::Document)),
            ("add-modified", &t.modified, Filter::Modified(Age::Today)),
            ("add-created", &t.created, Filter::Created(Age::Today)),
            ("add-size", &t.size, Filter::Size(SizeRange::Small)),
            ("add-tag", &t.tag, Filter::Tag(Tag::Red)),
        ] {
            criteria = criteria.child(self.chip(id, label.clone(), false).on_click(
                cx.listener(move |s, _, _, cx| s.change_query(|q| q.filters.push(filter), cx)),
            ));
        }
        if self.enabled(Command::SaveSearch) {
            criteria = criteria.child(
                self.chip("save-search", t.save.clone(), true)
                    .on_click(cx.listener(|s, _, w, cx| s.run(Command::SaveSearch, w, cx))),
            );
        }
        div()
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(scope)
            .child(criteria)
    }

    /// The floating View Options panel, Command-J.
    pub(super) fn view_options(&self, cx: &Context<Self>) -> Div {
        let t = &ui().files;
        let view = &self.view;
        let heading = |text: &str| {
            strong()
                .mt(px(6.))
                .text_size(px(11.))
                .text_color(self.colors.muted)
                .child(text.to_owned())
        };
        let check = |id: &'static str, label: &str, on: bool, change: fn(&mut files::View)| {
            row()
                .id(id)
                .h(px(20.))
                .gap(px(6.))
                .cursor_pointer()
                .child(div().w(px(12.)).child(if on { "✓" } else { "" }))
                .child(label.to_owned())
                .on_click(cx.listener(move |s, _, _, cx| {
                    change(&mut s.view);
                    s.save_view(cx);
                    s.load(s.selection(), cx);
                }))
        };
        let stepper =
            |id: &'static str, label: &str, value: u16, change: fn(&mut files::View, bool)| {
                let button = |more: bool| {
                    row()
                        .id((id, usize::from(more)))
                        .w(px(22.))
                        .justify_center()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(self.colors.line)
                        .cursor_pointer()
                        .child(if more { "+" } else { "−" })
                        .on_click(cx.listener(move |s, _, _, cx| {
                            change(&mut s.view, more);
                            s.save_view(cx);
                        }))
                };
                row()
                    .gap(px(6.))
                    .child(div().flex_1().child(label.to_owned()))
                    .child(button(false))
                    .child(div().w(px(28.)).text_center().child(value.to_string()))
                    .child(button(true))
            };
        let mut panel = div()
            .id("view-options")
            .occlude()
            .absolute()
            .top(px(48.))
            .right(px(12.))
            .w(px(250.))
            .max_h(relative(0.86))
            .overflow_y_scroll()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .rounded(px(12.))
            .border_1()
            .border_color(self.colors.line)
            .bg(self.colors.paper)
            .shadow_lg();
        panel = panel.child(heading(&t.sort_by));
        for (id, label, sort) in [
            ("sort-name", &t.name, Sort::Name),
            ("sort-kind", &t.kind, Sort::Kind),
            ("sort-modified", &t.modified, Sort::Modified),
            ("sort-created", &t.created, Sort::Created),
            ("sort-size", &t.size, Sort::Size),
        ] {
            let on = view.sort == sort;
            panel = panel.child(
                row()
                    .id(id)
                    .h(px(20.))
                    .gap(px(6.))
                    .cursor_pointer()
                    .child(div().w(px(12.)).child(if on { "✓" } else { "" }))
                    .child(label.clone())
                    .on_click(cx.listener(move |s, _, w, cx| s.run(Command::SortBy(sort), w, cx))),
            );
        }
        panel = panel.child(check(
            "folders-first",
            &t.folders_first,
            view.folders_first,
            |v| v.folders_first = !v.folders_first,
        ));
        panel = panel.child(heading(&t.group_by));
        for (id, label, group) in [
            ("group-none", &t.none, Group::None),
            ("group-name", &t.name, Group::Name),
            ("group-kind", &t.kind, Group::Kind),
            ("group-modified", &t.modified, Group::Modified),
            ("group-created", &t.created, Group::Created),
            ("group-size", &t.size, Group::Size),
        ] {
            let on = view.group == group;
            panel = panel.child(
                row()
                    .id(id)
                    .h(px(20.))
                    .gap(px(6.))
                    .cursor_pointer()
                    .child(div().w(px(12.)).child(if on { "✓" } else { "" }))
                    .child(label.clone())
                    .on_click(
                        cx.listener(move |s, _, w, cx| s.run(Command::GroupBy(group), w, cx)),
                    ),
            );
        }
        match view.mode {
            Mode::Icons => {
                panel = panel
                    .child(heading(""))
                    .child(stepper(
                        "icon-size",
                        &t.icon_size,
                        view.icon_size,
                        |v, more| {
                            let next = if more {
                                v.icon_size + 16
                            } else {
                                v.icon_size.saturating_sub(16)
                            };
                            v.icon_size = next.clamp(32, 128);
                        },
                    ))
                    .child(stepper(
                        "grid",
                        &t.grid_spacing,
                        view.grid_gap,
                        |v, more| {
                            let next = if more {
                                v.grid_gap + 1
                            } else {
                                v.grid_gap.saturating_sub(1)
                            };
                            v.grid_gap = next.min(4);
                        },
                    ))
                    .child(stepper("text", &t.text_size, view.text_size, |v, more| {
                        let next = if more {
                            v.text_size + 1
                        } else {
                            v.text_size - 1
                        };
                        v.text_size = next.clamp(10, 16);
                    }))
                    .child(check(
                        "labels-right",
                        &t.labels_right,
                        view.labels_right,
                        |v| v.labels_right = !v.labels_right,
                    ))
                    .child(check("item-info", &t.item_info, view.item_info, |v| {
                        v.item_info = !v.item_info
                    }));
            }
            Mode::List => {
                panel = panel
                    .child(heading(&t.columns))
                    .child(check(
                        "col-modified",
                        &t.modified,
                        view.column_modified,
                        |v| v.column_modified = !v.column_modified,
                    ))
                    .child(check("col-created", &t.created, view.column_created, |v| {
                        v.column_created = !v.column_created
                    }))
                    .child(check("col-size", &t.size, view.column_size, |v| {
                        v.column_size = !v.column_size
                    }))
                    .child(check("col-kind", &t.kind, view.column_kind, |v| {
                        v.column_kind = !v.column_kind
                    }))
                    .child(check(
                        "relative",
                        &t.relative_dates,
                        view.relative_dates,
                        |v| v.relative_dates = !v.relative_dates,
                    ))
                    .child(check("sizes", &t.folder_sizes, view.folder_sizes, |v| {
                        v.folder_sizes = !v.folder_sizes
                    }));
            }
            Mode::Columns | Mode::Gallery => {}
        }
        if let Some(folder) = self.folder().map(Path::to_owned) {
            let own = view.has_own(&folder);
            let mark = if own { "✓" } else { "" };
            panel = panel.child(heading("")).child(
                row()
                    .id("own-view")
                    .h(px(20.))
                    .gap(px(6.))
                    .cursor_pointer()
                    .child(div().w(px(12.)).child(mark))
                    .child(t.always_this_view.clone())
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.view.set_own(&folder, !own);
                        s.save_view(cx);
                        s.load(s.selection(), cx);
                    })),
            );
        }
        panel = panel.child(
            row()
                .id("use-defaults")
                .h(px(20.))
                .pl(px(18.))
                .cursor_pointer()
                .child(t.use_defaults.clone())
                .on_click(cx.listener(|s, _, _, cx| {
                    s.view.defaults = Some(s.view.current());
                    s.view.save(&s.home);
                    cx.notify();
                })),
        );
        panel = panel
            .child(heading(""))
            .child(check("thumbnails", &t.thumbnails, view.thumbnails, |v| {
                v.thumbnails = !v.thumbnails
            }))
            .child(check("hidden", &t.show_hidden, view.hidden, |v| {
                v.hidden = !v.hidden
            }))
            .child(check("sidebar-on", &t.show_sidebar, view.sidebar, |v| {
                v.sidebar = !v.sidebar
            }))
            .child(check(
                "preview-on",
                &t.preview_pane,
                view.preview_pane,
                |v| v.preview_pane = !v.preview_pane,
            ))
            .child(check("path-on", &t.path_bar, view.path_bar, |v| {
                v.path_bar = !v.path_bar
            }))
            .child(check("status-on", &t.status_bar, view.status_bar, |v| {
                v.status_bar = !v.status_bar
            }));
        div().child(panel)
    }

    /// The heading an item belongs under. The key orders the groups.
    fn group_of(&self, item: &Item) -> (u8, String) {
        let t = &ui().files;
        let by_age = |time| {
            [Age::Today, Age::Yesterday, Age::Week, Age::Month, Age::Year]
                .into_iter()
                .enumerate()
                .find(|(_, age)| files::age_of(time, *age))
                .map_or((5, t.older.clone()), |(i, age)| {
                    (i as u8, age_name(age).to_owned())
                })
        };
        match self.view.group {
            Group::None => (0, String::new()),
            Group::Name => {
                let first = item.name.chars().next().unwrap_or('#');
                if first.is_alphabetic() {
                    (1, first.to_uppercase().collect())
                } else {
                    (0, "#".into())
                }
            }
            Group::Kind => (item.family() as u8, family_name(item.family()).to_owned()),
            Group::Modified => by_age(item.modified),
            Group::Created => by_age(item.created),
            Group::Size => {
                if item.folder {
                    (9, t.folders.clone())
                } else {
                    let range = files::size_range(item.size);
                    (8 - range as u8, size_name(range).to_owned())
                }
            }
        }
    }

    /// Icon and list views split under headings. Rows differ in height, so the
    /// whole list is laid out, capped to keep that bounded.
    pub(super) fn grouped(&self, narrow: bool, cx: &Context<Self>) -> Stateful<Div> {
        let mut groups: std::collections::BTreeMap<(u8, String), Vec<usize>> = Default::default();
        for (i, item) in self.items.iter().enumerate().take(1000) {
            groups.entry(self.group_of(item)).or_default().push(i);
        }
        let mut body = div()
            .id("grouped")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .px(px(if self.view.mode == Mode::Icons {
                12.
            } else {
                0.
            }));
        for ((_, title), members) in groups {
            body = body.child(
                strong()
                    .px(px(10.))
                    .pt(px(10.))
                    .pb(px(3.))
                    .border_b_1()
                    .border_color(self.colors.line)
                    .text_size(px(12.))
                    .child(title),
            );
            if self.view.mode == Mode::Icons {
                let mut tiles = row().flex_wrap().items_start().gap(px(4.));
                for i in members {
                    tiles = tiles.child(self.icon_tile(i, cx));
                }
                body = body.child(tiles);
            } else {
                for i in members {
                    body = body.child(self.list_row(i, narrow, cx));
                }
            }
        }
        body
    }

    fn facts(&self, item: &Item) -> Div {
        let t = &ui().files;
        let size = if item.folder || item.app.is_some() {
            kind(item)
        } else {
            format!(
                "{} · {}",
                kind(item),
                files::size_text(item.size, &ui().decimal_mark)
            )
        };
        div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .text_size(px(12.))
            .child(strong().truncate().child(item.name.clone()))
            .child(div().text_color(self.colors.muted).child(size))
            .when(item.app.is_none(), |d| {
                d.child(format!("{}: {}", t.created, self.when(item.created)))
                    .child(format!("{}: {}", t.modified, self.when(item.modified)))
            })
    }

    /// One large preview over a strip of every item.
    pub(super) fn gallery(&self, cx: &Context<Self>) -> Div {
        let current = self
            .cursor
            .and_then(|i| self.items.get(i))
            .or(self.items.first());
        let stage = div()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .children(current.map(|item| {
                if item.family() == files::Family::Image && item.size < 40 * 1024 * 1024 {
                    div().flex_1().min_h(px(0.)).w_full().child(
                        img(item.path.clone())
                            .size_full()
                            .object_fit(ObjectFit::ScaleDown),
                    )
                } else {
                    div().child(self.face(item, 180.))
                }
            }))
            .children(current.map(|item| self.facts(item).items_center()));
        // Only the neighbours of the selection are drawn in the strip.
        let at = self.cursor.unwrap_or(0);
        let first = at.saturating_sub(12);
        let mut strip = row()
            .h(px(78.))
            .w_full()
            .flex_none()
            .justify_center()
            .gap(px(6.))
            .overflow_hidden()
            .border_t_1()
            .border_color(self.colors.line);
        for i in first..(first + 25).min(self.items.len()) {
            let item = &self.items[i];
            let thumb = row()
                .id(("strip", i))
                .size(px(60.))
                .flex_none()
                .justify_center()
                .rounded(px(8.))
                .when(self.selected.contains(&item.path), |d| {
                    d.bg(self.colors.selection)
                })
                .child(self.face(item, 48.));
            strip = strip.child(self.interactive(thumb, i, cx));
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .child(stage)
            .child(strip)
    }

    pub(super) fn preview_column(&self, _: &Context<Self>) -> Div {
        let chosen = self.chosen();
        div()
            .w(px(240.))
            .flex_none()
            .h_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.))
            .border_l_1()
            .border_color(self.colors.line)
            .overflow_hidden()
            .children(chosen.first().map(|item| self.face(item, 180.)))
            .children(chosen.first().map(|item| self.facts(item).w_full()))
    }
}
