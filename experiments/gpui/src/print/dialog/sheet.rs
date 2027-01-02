//! A single print sheet. The file chooser opens only after a PDF action.
use super::*;
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Choice {
    Paper,
    Sides,
    Orientation,
    Layout,
    Color,
    Scale,
}
impl Choice {
    fn assign(self, o: &mut Options, i: usize) {
        match self {
            Self::Paper => o.paper = i,
            Self::Sides => o.sides = i,
            Self::Orientation => o.orientation = i,
            Self::Layout => o.per_sheet = i,
            Self::Color => o.color = i,
            Self::Scale => o.scale = i,
        }
    }
}

impl Dialog {
    pub(super) fn validate(&mut self, cx: &mut Context<Self>) -> bool {
        self.options.pages = if self.custom {
            self.range.text.clone()
        } else {
            String::new()
        };
        self.error = self.custom
            && (self.options.pages.trim().is_empty() || self.options.ranges(false).is_none());
        cx.notify();
        !self.error
    }
    pub(super) fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        self.menu = None;
        self.choice = None;
        if self.printer == i {
            cx.notify();
            return;
        }
        self.printer = i;
        self.saving = false;
        self.generation += 1;
        if !self.native() {
            self.range = Field::default();
            self.custom = false;
        }
        self.error = false;
        self.caps = None;
        self.options = Caps::default().defaults();
        self.probing = i != 0;
        cx.notify();
        if i == 0 {
            if self.native() {
                self.options = Options::native_defaults();
            }
            if let Preview::Prepare(orientation) = self.prompt.preview {
                self.options.orientation = orientation;
            }
            if matches!(self.prompt.preview, Preview::Ready(..)) {
                self.save_sheet(cx)
            }
            return;
        }
        let ticket = self.generation;
        let queue = self.prompt.printers[i - 1].clone();
        let job = cx
            .background_executor()
            .spawn(async move { Caps::detect(&queue) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |s, cx| {
                if s.generation == ticket {
                    s.probing = false;
                    s.caps = result;
                    s.options = result.unwrap_or_default().defaults();
                    if s.native() {
                        s.options.orientation = s.options.orientation.max(1);
                        s.options.scale = 3;
                        s.options.per_sheet = 1;
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub(super) fn save_sheet(&mut self, cx: &mut Context<Self>) {
        if self.printer != 0 && !self.native() {
            self.select(0, cx);
            if self.saving {
                return;
            }
        }
        if !self.validate(cx) || !self.refresh(cx) {
            return;
        }
        self.saving = true;
        self.choice = None;
        self.menu = None;
        self.browse(self.folder.clone(), false, cx)
    }
    fn tiles(&self, file: Arc<fs::File>, cx: &mut Context<Self>) -> impl IntoElement {
        uniform_list(
            "print-pages",
            self.pages,
            cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                // GPUI measures item zero separately before asking for the
                // visible range. Evicting during measurement cancels page 2
                // on every frame. At most three rows fit plus the probe.
                if range != (0..1) {
                    s.thumbnails.retain(|i, _| range.contains(i));
                }
                range
                    .map(|i| {
                        let tile = s
                            .thumbnails
                            .entry(i)
                            .or_insert_with(|| {
                                let v = luma_pdf::Viewer::thumbnail(
                                    file.clone(),
                                    i as u32,
                                    (210., 292.),
                                    crate::locale::language(),
                                    cx,
                                );
                                cx.observe(&v, |s, v, cx| {
                                    let pages = v.read(cx).page_count() as usize;
                                    if pages > 0 && pages != s.pages {
                                        s.pages = pages;
                                        cx.notify()
                                    }
                                })
                                .detach();
                                v
                            })
                            .clone();
                        div()
                            .id(("print-tile", i))
                            .w_full()
                            .h(px(304.))
                            .cursor_pointer()
                            .child(tile)
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.review(w, cx);
                                if let Some(v) = &s.viewer {
                                    v.update(cx, |v, cx| v.show_page(i as u32, cx));
                                }
                            }))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.strip)
        .size_full()
    }
    pub(super) fn sheet(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let ready = self.refresh(cx);
        let native = self.native();
        let c = self.prefs.colors(w);
        let t = &ui().pdf;
        let button = |id: &'static str, label: &str, primary: bool| {
            row()
                .id(id)
                .h(px(29.))
                .min_w(px(80.))
                .px(px(14.))
                .justify_center()
                .rounded_full()
                .bg(if primary { c.accent } else { c.selection })
                .text_color(if primary { rgb(0xffffff) } else { c.ink })
                .cursor_pointer()
                .hover(|d| d.opacity(0.82))
                .child(label.to_owned())
        };
        let frame = base()
            .bg(c.paper)
            .border_1()
            .border_color(c.line)
            .rounded(px(22.))
            .overflow_hidden()
            .flex()
            .text_size(px(13.))
            .text_color(c.ink)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key));
        if let Some(viewer) = &self.viewer {
            return frame
                .flex_col()
                .p(px(16.))
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.))
                        .bg(c.side)
                        .rounded(px(13.))
                        .overflow_hidden()
                        .child(viewer.clone()),
                )
                .child(
                    row().justify_between().child(self.name.text.clone()).child(
                        button("back", &t.back, true)
                            .on_click(cx.listener(|s, _, w, cx| s.back(w, cx))),
                    ),
                );
        }
        let mut sidebar = div()
            .flex_none()
            .w(px(244.))
            .m(px(7.))
            .rounded(px(17.))
            .bg(c.side)
            .overflow_hidden()
            .flex()
            .flex_col()
            .items_center()
            .justify_center();
        let pdf = self.printer == 0;
        let prepare = matches!(self.prompt.preview, Preview::Prepare(_));
        let mut caps = self.caps.unwrap_or_default();
        if pdf && prepare {
            caps = Caps {
                paper: 14,
                orientation: 6,
                ranges: true,
                ..Default::default()
            }
        }
        if native {
            caps.ranges = true;
            caps.orientation = 6;
            caps.layout = 30;
            if pdf {
                caps.paper = 14;
            }
        }
        let o = &self.options;
        if native && !ready {
            let status = match &self.live.result {
                Some(Err(io::ErrorKind::InvalidInput)) => &t.unavailable_pages,
                Some(Err(_)) => &t.composition_failed,
                _ if self.custom && self.live.layout.is_none() => &t.bad_range,
                _ => &t.busy,
            };
            sidebar = sidebar.child(
                div()
                    .px(px(20.))
                    .text_center()
                    .text_color(c.muted)
                    .child(status.clone()),
            )
        } else if let Some(file) = self.preview_file() {
            sidebar = sidebar.child(self.tiles(file, cx))
        } else {
            let wide = o.orientation == 2;
            let (pw, ph) = match o.paper {
                1 => (170., 240.),
                3 => (150., 247.),
                _ => (176., 228.),
            };
            let (pw, ph) = if wide {
                (200., 200. * pw / ph)
            } else {
                (pw, ph)
            };
            let mut page = div()
                .w(px(pw))
                .h(px(ph))
                .bg(white())
                .shadow_md()
                .rounded(px(2.))
                .p(px(18.))
                .flex()
                .flex_col()
                .gap(px(6.));
            for i in 0..if wide { 9 } else { 16 } {
                page = page.child(
                    div()
                        .h(px(if i == 0 { 6. } else { 3. }))
                        .rounded_full()
                        .bg(rgb(if i == 0 { 0xc2c5cc } else { 0xe6e7eb }))
                        .when(i % 5 == 0, |d| d.w(px(pw * 0.42)))
                        .when(i == 0, |d| d.mb(px(6.))),
                );
            }
            sidebar = sidebar.child(page).child(
                div()
                    .mt(px(20.))
                    .max_w(px(208.))
                    .truncate()
                    .child(self.name.text.clone()),
            );
            if pdf && !self.saving && !matches!(self.prompt.preview, Preview::Unavailable) {
                sidebar = sidebar.child(
                    button("preview", &t.show_preview, false)
                        .mt(px(10.))
                        .on_click(cx.listener(|s, _, w, cx| {
                            if s.validate(cx) {
                                s.review(w, cx)
                            }
                        })),
                );
            }
        }
        let group = || {
            div()
                .rounded(px(13.))
                .bg(c.side)
                .px(px(13.))
                .flex()
                .flex_col()
                .flex_none()
        };
        let line = |title: &str| row().h(px(41.)).justify_between().child(title.to_owned());
        let rule = || div().h(px(1.)).bg(c.line);
        let arrow = || {
            row()
                .size(px(17.))
                .justify_center()
                .rounded_full()
                .bg(c.selection)
                .text_size(px(12.))
                .child("⌄")
        };
        let name = if pdf {
            "Luma PDF"
        } else {
            self.prompt.printers[self.printer - 1].as_str()
        };
        let mut header = group().child(
            line(&t.printer)
                .id("destination")
                .when(
                    !self.prompt.printers.is_empty()
                        && self.confirm.is_none()
                        && self.creating.is_none()
                        && !self.loading,
                    |d| {
                        d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                            s.choice = None;
                            s.menu = if s.menu.is_some() {
                                None
                            } else {
                                Some(s.printer)
                            };
                            cx.notify();
                        }))
                    },
                )
                .child(
                    row()
                        .gap(px(9.))
                        .child(strong().max_w(px(265.)).truncate().child(name.to_owned()))
                        .when(
                            !self.prompt.printers.is_empty()
                                && self.confirm.is_none()
                                && self.creating.is_none()
                                && !self.loading,
                            |d| d.child(arrow()),
                        ),
                ),
        );
        if let Some(chosen) = self.menu {
            let mut list = div()
                .id("queues")
                .max_h(px(180.))
                .overflow_y_scroll()
                .pb(px(8.));
            for (i, n) in std::iter::once("Luma PDF")
                .chain(self.prompt.printers.iter().map(String::as_str))
                .enumerate()
            {
                list = list.child(
                    row()
                        .id(("queue", i))
                        .h(px(28.))
                        .rounded(px(6.))
                        .px(px(9.))
                        .cursor_pointer()
                        .when(i == chosen, |d| d.bg(c.selection))
                        .hover(|d| d.bg(c.selection))
                        .child(n.to_owned())
                        .on_click(cx.listener(move |s, _, _, cx| s.select(i, cx))),
                );
            }
            header = header.child(list);
        }
        header = header.child(rule()).child(
            line(&t.document).child(
                div()
                    .max_w(px(300.))
                    .truncate()
                    .text_color(c.muted)
                    .child(self.name.text.clone()),
            ),
        );
        if self.saving {
            let mut right = div()
                .flex_1()
                .min_w_0()
                .pt(px(18.))
                .pl(px(10.))
                .pr(px(19.))
                .pb(px(4.))
                .flex()
                .flex_col();
            if let Preview::Prepare(orientation) = self.prompt.preview {
                self.options.orientation = orientation;
            }
            if matches!(self.prompt.preview, Preview::Ready(..)) {
                right = right.child(header)
            }
            return frame.child(sidebar).child(right.child(self.browser(w, cx)));
        }
        let mut pane = div()
            .id("print-controls")
            .overflow_y_scroll()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(header);
        if !pdf && self.caps.is_none() {
            pane = pane.child(
                div()
                    .px(px(12.))
                    .text_color(c.muted)
                    .child(if self.probing {
                        t.loading_printer.clone()
                    } else {
                        t.unknown.clone()
                    }),
            );
        }
        if caps.copies > 1 || caps.ranges {
            let mut main = group();
            if caps.copies > 1 {
                main = main.child(
                    line(&t.copies).child(
                        row()
                            .gap(px(8.))
                            .child(
                                row()
                                    .id("dec")
                                    .size(px(22.))
                                    .rounded_full()
                                    .justify_center()
                                    .bg(c.selection)
                                    .cursor_pointer()
                                    .child("−")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.options.copies =
                                            s.options.copies.saturating_sub(1).max(1);
                                        cx.notify()
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(34.))
                                    .text_center()
                                    .bg(c.card)
                                    .rounded(px(6.))
                                    .child(o.copies.to_string()),
                            )
                            .child(
                                row()
                                    .id("inc")
                                    .size(px(22.))
                                    .rounded_full()
                                    .justify_center()
                                    .bg(c.selection)
                                    .cursor_pointer()
                                    .child("+")
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.options.copies = (s.options.copies + 1).min(caps.copies);
                                        cx.notify()
                                    })),
                            ),
                    ),
                );
                if caps.ranges {
                    main = main.child(rule())
                }
            }
            if caps.ranges {
                let radio = |on: bool| {
                    row()
                        .size(px(14.))
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if on { c.accent } else { c.line })
                        .bg(if on { c.accent } else { c.card })
                        .when(on, |d| {
                            d.child(div().size(px(6.)).rounded_full().bg(white()))
                        })
                };
                let (a, b, d) = self.range.parts();
                main = main
                    .child(div().mt(px(9.)).mb(px(3.)).child(t.pages.clone()))
                    .child(
                        row()
                            .id("all")
                            .h(px(26.))
                            .gap(px(7.))
                            .cursor_pointer()
                            .child(radio(!self.custom))
                            .child(t.all_pages.clone())
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.custom = false;
                                s.error = false;
                                cx.notify()
                            })),
                    )
                    .child(
                        row()
                            .id("range")
                            .mb(px(10.))
                            .h(px(30.))
                            .gap(px(7.))
                            .cursor_pointer()
                            .child(radio(self.custom))
                            .child(t.range.clone())
                            .child(
                                row()
                                    .w(px(200.))
                                    .h(px(25.))
                                    .px(px(7.))
                                    .bg(c.card)
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(if self.custom { c.accent } else { c.line })
                                    .overflow_hidden()
                                    .child(a.to_owned())
                                    .child(div().bg(c.selection).child(b.to_owned()))
                                    .when(self.custom && b.is_empty(), |d| {
                                        d.child(div().w(px(1.)).h(px(15.)).bg(c.accent))
                                    })
                                    .child(d.to_owned())
                                    .when(self.range.text.is_empty(), |d| {
                                        d.child(div().text_color(c.muted).child("1, 3–5"))
                                    }),
                            )
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.custom = true;
                                s.error = false;
                                cx.notify()
                            })),
                    );
            }
            pane = pane.child(main);
        }

        let mut rows = Vec::new();
        let mut count = 0;
        let mut pick = |kind: Choice,
                        id: &'static str,
                        title: &str,
                        mask: u8,
                        selected: usize,
                        labels: &[&str]| {
            if mask == 0 {
                return;
            }
            if count > 0 {
                rows.push(rule().into_any_element());
            }
            count += 1;
            let mut item = line(title)
                .id(id)
                .cursor_pointer()
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.menu = None;
                    s.choice = if s.choice == Some(kind) {
                        None
                    } else {
                        Some(kind)
                    };
                    cx.notify()
                }))
                .child(
                    row()
                        .gap(px(9.))
                        .child(labels[selected].to_owned())
                        .child(arrow()),
                )
                .into_any_element();
            if kind == Choice::Color && mask == 6 && selected != 0 {
                let enabled = selected == 1;
                item = line(&t.print_color)
                    .id("toggle-color")
                    .cursor_pointer()
                    .child(
                        row()
                            .w(px(34.))
                            .h(px(20.))
                            .rounded_full()
                            .p(px(2.))
                            .bg(if enabled { c.accent } else { c.selection })
                            .when(enabled, |d| d.justify_end())
                            .child(div().size(px(16.)).rounded_full().bg(white()).shadow_sm()),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.choice = None;
                        s.options.color = if enabled { 2 } else { 1 };
                        cx.notify()
                    }))
                    .into_any_element();
            }
            if mask.count_ones() == 1 {
                let only = mask.trailing_zeros() as usize;
                item = line(title)
                    .child(div().text_color(c.muted).child(labels[only].to_owned()))
                    .into_any_element();
            }
            if kind == Choice::Orientation && mask == 6 && selected != 0 {
                let mut choices = row().gap(px(14.));
                for i in 1..=2 {
                    choices = choices.child(
                        row()
                            .id(("orient", i))
                            .gap(px(6.))
                            .cursor_pointer()
                            .child(
                                div()
                                    .rounded_full()
                                    .size(px(14.))
                                    .bg(c.card)
                                    .border_color(if i == selected { c.accent } else { c.line })
                                    .when(i == selected, |d| d.border_4())
                                    .when(i != selected, |d| d.border_1()),
                            )
                            .child(labels[i].to_owned())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.choice = None;
                                s.options.orientation = i;
                                cx.notify()
                            })),
                    );
                }
                item = line(title).child(choices).into_any_element();
            }
            rows.push(item);
            if self.choice == Some(kind) {
                let mut menu = div().bg(c.card).rounded(px(8.)).p(px(4.)).mb(px(8.));
                let fixed = native
                    && (matches!(kind, Choice::Scale | Choice::Layout)
                        || (pdf && kind == Choice::Paper));
                for (i, text) in labels.iter().enumerate().skip(usize::from(fixed)) {
                    if i != 0 && (mask & (1 << i)) == 0 {
                        continue;
                    }
                    menu = menu.child(
                        row()
                            .id((id, i))
                            .h(px(if fixed { 23. } else { 26. }))
                            .rounded(px(5.))
                            .gap(px(6.))
                            .px(px(8.))
                            .cursor_pointer()
                            .hover(|d| d.bg(c.selection))
                            .child(
                                div()
                                    .w(px(14.))
                                    .text_color(c.accent)
                                    .child(if selected == i { "✓" } else { "" }),
                            )
                            .child(text.to_string())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                kind.assign(&mut s.options, i);
                                s.choice = None;
                                cx.notify()
                            })),
                    );
                }
                rows.push(menu.into_any_element());
            }
        };
        pick(
            Choice::Color,
            "color",
            &t.color,
            caps.color,
            o.color,
            &[&t.auto, &t.color, &t.mono],
        );
        pick(
            Choice::Sides,
            "sides",
            &t.sides,
            caps.sides,
            o.sides,
            &[&t.auto, &t.off, &t.long, &t.short],
        );
        pick(
            Choice::Paper,
            "paper",
            &t.paper,
            caps.paper,
            o.paper,
            &[&t.auto, "A4    210 × 297 mm", &t.letter, &t.legal],
        );
        pick(
            Choice::Orientation,
            "orient",
            &t.orientation,
            caps.orientation,
            o.orientation,
            &[&t.auto, &t.portrait, &t.landscape],
        );
        if native || (pdf && prepare) {
            pick(
                Choice::Scale,
                "scale",
                &t.scale,
                30,
                o.scale,
                &[&t.auto, "75%", "90%", "100%", "125%"],
            )
        }
        pick(
            Choice::Layout,
            "layout",
            &t.layout,
            caps.layout,
            o.per_sheet,
            &[&t.auto, "1", "2", "4", "6"],
        );
        if count > 0 {
            pane = pane
                .child(
                    row()
                        .id("disclose")
                        .gap(px(6.))
                        .cursor_pointer()
                        .child(if self.advanced { "⌄" } else { "›" })
                        .child(strong().child(t.layout_group.clone()))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.advanced = !s.advanced;
                            s.choice = None;
                            cx.notify()
                        })),
                )
                .when(self.advanced, |d| d.child(group().children(rows)));
        }
        if pdf && !prepare && !native {
            pane = pane.child(
                group().child(line(&t.prepared).child(div().text_color(c.muted).child("PDF"))),
            );
        }
        let action = if pdf { &t.destination } else { &t.print };
        let footer = row()
            .flex_none()
            .h(px(54.))
            .gap(px(8.))
            .when(!pdf, |d| {
                d.child(
                    button("pdf", "PDF", false)
                        .on_click(cx.listener(|s, _, _, cx| s.save_sheet(cx))),
                )
            })
            .child(
                div()
                    .flex_1()
                    .text_size(px(11.))
                    .text_color(rgb(0xc33934))
                    .when(self.error, |d| d.child(t.bad_range.clone())),
            )
            .child(
                button("cancel", &t.cancel, false)
                    .on_click(cx.listener(|s, _, w, _| s.finish(None, w))),
            )
            .child(
                button("accept", action, true)
                    .when(self.probing || !ready, |d| d.opacity(0.45))
                    .on_click(cx.listener(|s, _, w, cx| s.accept(w, cx))),
            );
        frame.child(sidebar).child(
            div()
                .flex_1()
                .min_w_0()
                .pt(px(18.))
                .pl(px(10.))
                .pr(px(19.))
                .pb(px(4.))
                .flex()
                .flex_col()
                .child(pane)
                .child(footer),
        )
    }
}
