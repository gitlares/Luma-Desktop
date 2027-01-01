//! Render visible rows only. Keep one encoded copy per visible image.
use super::*;
use gpui::{
    AnyElement, Div, HighlightStyle, Hsla, Image, ImageFormat, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, Rgba, ScrollEvent, SharedString, StyledText, canvas, img,
};
use std::{collections::HashMap, ops::Range, sync::Arc};
use wezterm_term::{
    Terminal,
    color::SrgbaTuple,
    image::{ImageCell, ImageDataType},
};

#[derive(Default)]
pub struct Grid {
    plain: PlainRows,
    offset: usize,
    hit: Option<(usize, usize)>,
    selection: Option<(usize, usize)>,
    drag: Option<usize>,
    pictures: HashMap<[u8; 32], Arc<Image>>,
}
// A screen's worth of text, never a second scrollback. Stable row numbers
// survive ordinary scrolling. The engine reserves revision zero for dirty lines.
#[derive(Default)]
struct PlainRows {
    cols: usize,
    slots: Vec<Option<(isize, usize, SharedString)>>,
}
impl PlainRows {
    fn prepare(&mut self, cols: usize, rows: usize) {
        if self.cols != cols || self.slots.len() != rows {
            self.cols = cols;
            self.slots = vec![None; rows];
        }
    }

    fn text(
        &mut self,
        row: isize,
        revision: usize,
        read: impl FnOnce() -> Option<SharedString>,
    ) -> Option<SharedString> {
        let index = row.rem_euclid(self.slots.len() as isize) as usize;
        let slot = &mut self.slots[index];
        if revision != 0
            && let Some((id, version, text)) = slot
            && (*id, *version) == (row, revision)
        {
            return Some(text.clone());
        }
        let text = read();
        *slot = text.as_ref().map(|s| (row, revision, s.clone()));
        text
    }
}

fn color(SrgbaTuple(r, g, b, a): SrgbaTuple) -> Hsla {
    Rgba { r, g, b, a }.into()
}
fn inline_picture(cell: &ImageCell) -> Option<Arc<Image>> {
    let data = cell.image_data().data();
    let ImageDataType::EncodedFile(bytes) = &*data else {
        return None;
    };
    if bytes.len() > 4 * 1024 * 1024 {
        return None;
    }
    let format = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ImageFormat::Png
    } else if bytes.starts_with(&[255, 216, 255]) {
        ImageFormat::Jpeg
    } else {
        return None;
    };
    let (w, h) = data.dimensions().ok()?;
    if w == 0 || h == 0 || w.saturating_mul(h) > 4_194_304 {
        return None;
    }
    Some(Arc::new(Image::from_bytes(format, bytes.clone())))
}
fn index(p: Point<Pixels>, cols: usize, rows: usize) -> usize {
    let x = ((f32::from(p.x) - PAD) / CELL) as usize;
    let y = ((f32::from(p.y) - TOP - PAD) / LINE) as usize;
    y.min(rows - 1) * cols + x.min(cols - 1)
}
impl Grid {
    pub fn advance(&mut self, t: &mut Terminal, bytes: &[u8]) {
        let pinned = self.offset > 0 || self.selection.is_some() || self.drag.is_some();
        let top = pinned.then(|| t.screen().phys_to_stable_row_index(self.visible(t).start));
        let alt = t.is_alt_screen_active();
        t.advance_bytes(bytes);
        self.hit = None;
        if alt != t.is_alt_screen_active() {
            self.reset();
            self.plain = PlainRows::default();
        } else if let Some(top) = top {
            let screen = t.screen();
            let row = screen.stable_row_to_phys(top);
            self.offset = screen.phys_row(0).saturating_sub(row.unwrap_or(0));
            if row.is_none() {
                self.clear_selection();
            }
        }
    }
    fn clear_selection(&mut self) {
        self.drag = None;
        self.selection = None;
        self.hit = None;
    }
    pub fn reset(&mut self) -> bool {
        let changed = self.selection.take().is_some() || self.offset > 0;
        self.drag = None;
        self.offset = 0;
        changed
    }
    fn range(&self) -> Range<usize> {
        self.selection
            .map(|(a, b)| a.min(b)..a.max(b) + 1)
            .unwrap_or(0..0)
    }
    fn visible(&self, t: &Terminal) -> Range<usize> {
        let screen = t.screen();
        let start = screen.phys_row(0).saturating_sub(self.offset);
        start..start + screen.physical_rows
    }
    pub fn selected(&self, t: &Terminal) -> Option<String> {
        let range = self.range();
        if range.is_empty() {
            return None;
        }
        let mut text = String::new();
        let mut wrapped = false;
        let cols = t.screen().physical_cols;
        let visible = self.visible(t);
        t.screen().for_each_phys_line(|row, line| {
            if !visible.contains(&row) {
                return;
            }
            let y = row - visible.start;

            if !(range.start / cols..=(range.end - 1) / cols).contains(&y) {
                return;
            }
            if y > range.start / cols && !wrapped {
                text.push('\n');
            }
            for cell in line.visible_cells() {
                if range.contains(&(y * cols + cell.cell_index())) {
                    text.push_str(cell.str());
                }
            }
            wrapped = line.last_cell_was_wrapped();
            if !wrapped {
                text.truncate(text.trim_end_matches(' ').len());
            }
        });
        Some(text)
    }
    fn word(&mut self, t: &Terminal, i: usize) {
        use wezterm_term::DoubleClickRange::{Range, RangeWithWrap};
        let cols = t.screen().physical_cols;
        let row = self.visible(t).start + i / cols;
        self.selection = None;
        t.screen().for_each_phys_line(|r, line| {
            if r == row {
                let (Range(span) | RangeWithWrap(span)) =
                    line.compute_double_click_range(i % cols, |s| {
                        s.chars()
                            .next()
                            .is_some_and(|c| c.is_alphanumeric() || c == '_')
                    });
                if !span.is_empty() {
                    let base = i / cols * cols;
                    self.selection = Some((base + span.start, base + span.end - 1));
                }
            }
        });
    }
    pub fn find(&mut self, t: &Terminal, q: &str, again: bool) -> bool {
        let screen = t.screen();
        let bottom = screen.phys_row(0);
        let rows = screen.physical_rows;
        let cols = screen.physical_cols;
        self.selection = None;
        if q.is_empty() {
            self.hit = None;
            self.offset = 0;
            return true;
        }
        let previous = if again { self.hit } else { None };
        let mut last = None;
        let mut before = None;
        screen.for_each_phys_line(|r, line| {
            let text = line.as_str();
            for (i, _) in text.match_indices(q) {
                let loc = (r, i);
                last = Some(loc);
                if previous.is_some_and(|prev| loc < prev) {
                    before = Some(loc);
                }
            }
        });
        self.hit = before.or(last);
        let Some((r, i)) = self.hit else { return false };
        let top = r.saturating_sub(rows / 2).min(bottom);
        self.offset = bottom - top;
        screen.for_each_phys_line(|row, line| {
            if row != r {
                return;
            }
            let mut byte = 0;
            let mut start = None;
            let mut end = 0;
            for cell in line.visible_cells() {
                let next = byte + cell.str().len();
                if next > i && byte < i + q.len() {
                    start.get_or_insert(cell.cell_index());
                    end = cell.cell_index();
                }
                byte = next;
            }
            let base = (r - top) * cols;
            self.selection = start.map(|x| (base + x, base + end));
        });
        true
    }
    pub fn draw(
        &mut self,
        t: &Terminal,
        w: &Window,
        cx: &mut Context<View>,
        multiple: bool,
        profile: Profile,
    ) -> Div {
        let screen = t.screen();
        let (cols, rows) = (screen.physical_cols, screen.physical_rows);
        let palette = t.palette();
        let range = self.range();
        let mut pictures = HashMap::new();
        let mut elements: Vec<AnyElement> = Vec::new();
        let mut plain_rows = Vec::with_capacity(rows);
        let mut overlays = Vec::new();
        let plain = wezterm_term::CellAttributes::default();
        let cacheable = !t.is_alt_screen_active();
        self.plain.prepare(cols, if cacheable { rows } else { 0 });
        let batch = w.scale_factor().fract() == 0.;
        // with_phys_lines uses absolute offsets for the second slice of a
        // wrapped deque in the pinned engine. Visit rows without cloning them.
        let visible = self.visible(t);
        screen.for_each_phys_line(|row, line| {
            if !visible.contains(&row) {
                return;
            }
            let y = row - visible.start;

            let read = || {
                if !line.visible_cells().all(|c| c.attrs() == &plain) {
                    return None;
                }
                let mut text = line.as_str().into_owned();
                text.truncate(text.trim_end_matches(' ').len());
                Some(SharedString::from(text))
            };
            if range.is_empty()
                && let Some(text) = if cacheable {
                    self.plain.text(
                        screen.phys_to_stable_row_index(row),
                        line.current_seqno(),
                        read,
                    )
                } else {
                    read()
                }
            {
                if !text.is_empty() {
                    if batch {
                        plain_rows.push((y, text));
                    } else {
                        // Retain GPUI's layout snapping for fractional grid positions.
                        elements.push(
                            div()
                                .absolute()
                                .top(px(y as f32 * LINE))
                                .child(text)
                                .into_any_element(),
                        );
                    }
                }
                return;
            }
            let mut text = String::with_capacity(cols);
            let mut highlights = vec![];
            let mut last = None;
            let mut start = 0;
            for cell in line.visible_cells() {
                let x = cell.cell_index();
                let a = cell.attrs();
                let mut fg = color(palette.resolve_fg(a.foreground()));
                let mut bg = color(palette.resolve_bg(a.background()));
                if a.reverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if range.contains(&(y * cols + x)) {
                    bg = rgb(0x285993).into();
                    fg = rgb(0xffffff).into();
                }
                use wezterm_term::{Intensity, Underline};
                let style = HighlightStyle {
                    color: Some(if a.invisible() { bg } else { fg }),
                    background_color: Some(bg),
                    font_weight: (a.intensity() == Intensity::Bold).then_some(FontWeight::BOLD),
                    font_style: a.italic().then_some(gpui::FontStyle::Italic),
                    fade_out: (a.intensity() == Intensity::Half && !a.invisible()).then_some(0.5),
                    underline: (a.underline() != Underline::None && !a.invisible()).then_some(
                        gpui::UnderlineStyle {
                            thickness: px(1.),
                            color: None,
                            wavy: a.underline() == Underline::Curly,
                        },
                    ),
                    strikethrough: (a.strikethrough() && !a.invisible()).then_some(
                        gpui::StrikethroughStyle {
                            thickness: px(1.),
                            color: None,
                        },
                    ),
                };
                if last != Some(style) {
                    if let Some(previous) = last {
                        highlights.push((start..text.len(), previous));
                    }
                    last = Some(style);
                    start = text.len();
                }
                text.push_str(cell.str());
                if let Some(images) = a.images() {
                    for part in images {
                        let origin = part.top_left();
                        // Draw once per placement, including clipped rows during scrollback.
                        if *origin.x != 0. || (*origin.y != 0. && y != 0) {
                            continue;
                        }
                        let end = part.bottom_right();
                        let width = CELL / (*end.x - *origin.x);
                        let height = LINE / (*end.y - *origin.y);
                        if !(0.0..=16384.).contains(&width) || !(0.0..=16384.).contains(&height) {
                            continue;
                        }
                        let id = part.image_data().hash();
                        if let Some(image) = self
                            .pictures
                            .get(&id)
                            .cloned()
                            .or_else(|| inline_picture(&part))
                        {
                            pictures.insert(id, image.clone());
                            overlays.push(
                                img(image)
                                    .absolute()
                                    .left(px(x as f32 * CELL))
                                    .top(px(y as f32 * LINE - *origin.y * height))
                                    .w(px(width))
                                    .h(px(height))
                                    .into_any_element(),
                            );
                        }
                    }
                }
            }
            if let Some(style) = last {
                highlights.push((start..text.len(), style));
            }
            if !text.is_empty() {
                elements.push(
                    div()
                        .absolute()
                        .top(px(y as f32 * LINE))
                        .child(StyledText::new(text).with_highlights(highlights))
                        .into_any_element(),
                );
            }
        });
        self.pictures = pictures;
        // Grid positions are known. Skip one flex layout and measurement per
        // plain row, retaining GPUI shaping, font fallback and glyph caching.
        if !plain_rows.is_empty() {
            elements.push(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        let style = window.text_style();
                        let size = style.font_size.to_pixels(window.rem_size());
                        for (y, text) in plain_rows {
                            let mut origin = bounds.origin;
                            origin.y += px(y as f32 * LINE);
                            let run = style.to_run(text.len());
                            let line = window.text_system().shape_line(text, size, &[run], None);
                            let _ =
                                line.paint(origin, px(LINE), style.text_align, None, window, cx);
                        }
                    },
                )
                .absolute()
                .size_full()
                .into_any_element(),
            );
        }
        elements.extend(overlays);
        let cursor = t.cursor_pos();
        if self.offset == 0 && w.is_window_active() && cursor.visibility == Default::default() {
            elements.push(
                div()
                    .absolute()
                    .left(px(cursor.x as f32 * CELL))
                    .top(px(cursor.y as f32 * LINE))
                    .w(px(2.))
                    .h(px(LINE))
                    .bg(rgb(profile.cursor()))
                    .into_any_element(),
            );
        }
        div()
            .relative()
            .m(px(PAD))
            .w(px(cols as f32 * CELL))
            .h(px(rows as f32 * LINE))
            .overflow_hidden()
            .font_family("DejaVu Sans Mono")
            .text_color(color(palette.foreground))
            .text_size(px(14.95))
            .line_height(px(LINE))
            .whitespace_nowrap()
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                    let i = position(e.position, cols, rows, multiple);
                    let tab = v.tab();
                    if !report(tab, i, Kind::Press, Button::Left, e.modifiers) {
                        tab.grid.clear_selection();
                        if e.click_count == 2 {
                            tab.grid.word(&tab.session.term, i);
                        } else {
                            tab.grid.drag = Some(i);
                        }
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |v, e: &gpui::MouseUpEvent, _, _| {
                    v.tab().grid.drag = None;
                    report(
                        v.tab(),
                        position(e.position, cols, rows, multiple),
                        Kind::Release,
                        Button::Left,
                        e.modifiers,
                    );
                }),
            )
            .on_mouse_move(cx.listener(move |v, e: &MouseMoveEvent, _, cx| {
                let i = position(e.position, cols, rows, multiple);
                let tab = v.tab();
                if report(
                    tab,
                    i,
                    Kind::Move,
                    if e.dragging() {
                        Button::Left
                    } else {
                        Button::None
                    },
                    e.modifiers,
                ) {
                    return;
                }
                if e.dragging()
                    && let Some(start) = tab.grid.drag
                    && tab.grid.selection != Some((start, i))
                    && (start != i || tab.grid.selection.is_some())
                {
                    tab.grid.selection = Some((start, i));
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(move |v, e: &ScrollEvent, _, cx| {
                let tab = v.tab();
                let delta = (f32::from(e.delta.pixel_delta(px(LINE)).y) / LINE).round() as isize;
                if delta == 0 {
                    return;
                }
                let n = delta.unsigned_abs().min(64);
                if report(
                    tab,
                    position(e.position, cols, rows, multiple),
                    Kind::Press,
                    if delta > 0 {
                        Button::WheelUp(n)
                    } else {
                        Button::WheelDown(n)
                    },
                    e.modifiers,
                ) {
                    return;
                }
                if tab.session.term.is_alt_screen_active() {
                    for _ in 0..n {
                        let _ = tab.session.term.key_down(
                            if delta > 0 {
                                wezterm_term::KeyCode::UpArrow
                            } else {
                                wezterm_term::KeyCode::DownArrow
                            },
                            wezterm_term::KeyModifiers::empty(),
                        );
                    }
                    return;
                }
                let max = tab.session.term.screen().phys_row(0);
                let offset = tab.grid.offset.saturating_add_signed(delta).min(max);
                if offset != tab.grid.offset {
                    tab.grid.offset = offset;
                    tab.grid.clear_selection();
                    cx.notify();
                }
            }))
            .children(elements)
    }
}

#[test]
fn reverse_selection() {
    let grid = Grid {
        selection: Some((8, 2)),
        ..Default::default()
    };
    assert_eq!(grid.range(), 2..9);
    assert_eq!(index(gpui::point(px(15.), px(65.)), 80, 24), 0);
}

use wezterm_term::{KeyModifiers, MouseButton as Button, MouseEvent, MouseEventKind as Kind};
fn position(mut p: Point<Pixels>, cols: usize, rows: usize, multiple: bool) -> usize {
    if multiple {
        p.y -= px(BAR);
    }
    index(p, cols, rows)
}
fn report(tab: &mut Tab, i: usize, kind: Kind, button: Button, m: gpui::Modifiers) -> bool {
    let t = &mut tab.session.term;
    if !t.is_mouse_grabbed() || m.shift {
        return false;
    }
    let cols = t.screen().physical_cols;
    let mut modifiers = KeyModifiers::empty();
    if m.alt {
        modifiers |= KeyModifiers::ALT;
    }
    if m.control {
        modifiers |= KeyModifiers::CTRL;
    }
    let _ = t.mouse_event(MouseEvent {
        kind,
        button,
        modifiers,
        x: i % cols,
        y: (i / cols) as _,
        x_pixel_offset: 0,
        y_pixel_offset: 0,
    });
    true
}

#[test]
fn plain_rows_follow_scroll_and_invalidate_on_edits() {
    let mut cache = PlainRows::default();
    cache.prepare(80, 2);
    let first = || Some(SharedString::from("first"));
    cache.text(4, 1, first);
    cache.text(5, 1, first);
    cache.text(6, 1, || Some("last".into()));
    assert_eq!(
        cache.text(5, 1, || panic!("unchanged")).as_deref(),
        Some("first")
    );
    assert_eq!(cache.text(4, 1, first).as_deref(), Some("first"));
    assert!(cache.text(4, 2, || None).is_none());
    cache.text(5, 0, first);
    assert!(cache.text(5, 0, || None).is_none());
    cache.text(5, 3, first);
    cache.prepare(40, 2);
    assert!(cache.text(5, 3, || None).is_none());
}

#[test]
fn copy_wrapped_word_and_pin_history() {
    let mut t = Terminal::new(
        geometry(96., 152.),
        Arc::new(Profile::default()),
        "test",
        "1",
        Box::new(std::io::sink()),
    );
    let mut g = Grid::default();
    g.advance(&mut t, b"abcdefghij\r\nnext\r\n");
    g.selection = Some((0, 19));
    assert_eq!(g.selected(&t).as_deref(), Some("abcdefghij\nnext"));
    g.word(&t, 17);
    assert_eq!(g.selected(&t).as_deref(), Some("next"));
    g.advance(&mut t, b"more\r\nmore\r\n");
    assert_eq!(g.selected(&t).as_deref(), Some("next"));
    assert_eq!(g.offset, 2);
    g.clear_selection();
    g.advance(&mut t, b"another\r\n");
    assert_eq!(g.offset, 3);
    g.advance(&mut t, b"\x1b[?1049h");
    assert_eq!(g.offset, 0);
}
