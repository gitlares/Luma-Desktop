//! Window-local document chooser. Directory reads run off the GPUI thread.
use super::*;
use std::{fs, path::Path};

struct Item {
    name: String,
    folder: bool,
}

fn listing(folder: &Path, pdf: bool) -> Result<Vec<Item>, Problem> {
    let mut items = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') || name.chars().any(char::is_control) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let folder = kind.is_dir() || (kind.is_symlink() && entry.path().is_dir());
        if folder
            || ((kind.is_file() || kind.is_symlink())
                && if pdf {
                    entry
                        .path()
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
                } else {
                    files::rich(&entry.path()).is_ok()
                })
        {
            items.push(Item { name, folder });
        }
    }
    items.sort_by_cached_key(|item| (!item.folder, item.name.to_lowercase()));
    Ok(items)
}

pub(super) struct Picker {
    pub mode: TaskKind,
    pub entry: Entity<EditorView>,
    folder: PathBuf,
    items: Option<Vec<Item>>,
    scroll: UniformListScrollHandle,
    pub selected: Option<usize>,
}

impl Picker {
    pub fn path(&self, cx: &App) -> Result<PathBuf, Problem> {
        let doc = self.entry.read(cx).editor().document();
        if doc.blocks().len() != 1 {
            return Err(Problem::Unsupported);
        }
        let name = doc.blocks()[0].text_content();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(Problem::Unsupported);
        }
        let mut path = self.folder.join(name);
        if self.mode == ExportPdf && path.extension().is_none() {
            path.set_extension("pdf");
        }
        Ok(path)
    }

    pub fn move_selection(&mut self, down: bool) {
        let Some(items) = &self.items else { return };
        let len = if self.mode == Open {
            items.len()
        } else {
            items.partition_point(|i| i.folder)
        };
        if len == 0 {
            return;
        }
        let index = match self.selected {
            None if down => 0,
            None => len - 1,
            Some(i) if down => (i + 1).min(len - 1),
            Some(i) => i.saturating_sub(1),
        };
        self.selected = Some(index);
        self.scroll.scroll_to_item(index, ScrollStrategy::Center);
    }

    pub fn chosen(&self) -> Option<(PathBuf, bool)> {
        let item = self.items.as_ref()?.get(self.selected?)?;
        Some((self.folder.join(&item.name), item.folder))
    }
}

impl TrazoWindow {
    pub(super) fn prompt(&mut self, mode: TaskKind, w: &mut Window, cx: &mut Context<Self>) {
        self.search = None;
        let folder = self
            .file
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("/"));
        let cfg = EditorConfig::builder().plugin(paragraph()).build().unwrap();
        let base = if mode == ExportPdf {
            self.file
                .path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or(self.labels.untitled)
        } else {
            self.labels.untitled
        };
        let name = if mode == ExportPdf {
            format!("{base}.pdf")
        } else if mode == Open {
            String::new()
        } else {
            format!("{}.rtf", self.labels.untitled)
        };
        let entry = cfg
            .open(
                DocumentSource::Blocks(vec![gpdoc::Node::textblock("paragraph", name)]),
                cx,
            )
            .unwrap();
        if matches!(mode, SaveAs | ExportPdf) {
            let stem = base.encode_utf16().count();
            entry.update(cx, |e, cx| {
                let _ = e.select_document(
                    gpdoc::Selection::Text {
                        anchor: gpdoc::DocPos(1),
                        head: gpdoc::DocPos(stem + 1),
                    },
                    w,
                    cx,
                );
            });
        }
        self.field = Some(Picker {
            mode,
            entry,
            folder: folder.clone(),
            items: None,
            scroll: Default::default(),
            selected: None,
        });
        self.browse(folder, w, cx);
    }

    pub(super) fn browse(&mut self, folder: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let Some(picker) = &mut self.field else {
            return;
        };
        self.error = None;
        picker.folder = folder.clone();
        picker.items = None;
        picker.selected = None;
        picker.scroll = Default::default();
        let id = picker.entry.entity_id();
        let pdf = picker.mode == ExportPdf;
        self.focus(w, cx);
        cx.notify();
        let job = cx
            .background_executor()
            .spawn(async move { (listing(&folder, pdf), folder) });
        cx.spawn(async move |this, cx| {
            let (result, folder) = job.await;
            let _ = this.update(cx, |s, cx| {
                let Some(p) = &mut s.field else { return };
                if p.entry.entity_id() != id || p.folder != folder {
                    return;
                }
                match result {
                    Ok(items) => p.items = Some(items),
                    Err(e) => {
                        p.items = Some(Vec::new());
                        s.error = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn file_row(&self, p: &Picker, i: usize, item: &Item, cx: &Context<Self>) -> AnyElement {
        let enabled = item.folder || p.mode == Open;
        let kind = if item.folder {
            self.labels.folder
        } else if p.mode == ExportPdf {
            "PDF"
        } else if files::rich(Path::new(&item.name)) == Ok(true) {
            "RTF"
        } else {
            "TXT"
        };
        row()
            .id(("file", i))
            .w_full()
            .h(px(34.))
            .px(px(20.))
            .gap(px(12.))
            .when(p.selected == Some(i), |d| d.bg(rgb(0xece6ff)))
            .when(!enabled, |d| d.text_color(rgb(0x777480)))
            .when(enabled, |d| {
                d.cursor_pointer()
                    .hover(|h| h.bg(rgb(0xf1edff)))
                    .on_mouse_down(MouseButton::Left, |_, w, cx| {
                        w.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if let Some(p) = &mut s.field {
                            p.selected = Some(i);
                        }
                        s.act(Submit, w, cx)
                    }))
            })
            .child(
                div()
                    .w(px(66.))
                    .text_size(px(12.))
                    .text_color(rgb(if item.folder { 0x6747ce } else { 0x655b78 }))
                    .child(kind),
            )
            .child(div().min_w_0().flex_1().truncate().child(item.name.clone()))
            .when(item.folder, |d| d.child("›"))
            .into_any_element()
    }

    pub(super) fn picker_view(&self, p: &Picker, cx: &Context<Self>) -> Div {
        let l = self.labels;
        let parent = p.folder.parent().map(PathBuf::from);
        let len = p.items.as_ref().map_or(0, Vec::len);
        let header = row()
            .gap(px(8.))
            .h(px(38.))
            .px(px(16.))
            .flex_shrink_0()
            .when_some(parent, |d, path| {
                d.child(
                    row()
                        .id("parent")
                        .cursor_pointer()
                        .rounded_md()
                        .px(px(9.))
                        .py(px(5.))
                        .bg(rgb(0xefeafc))
                        .text_color(rgb(0x5036ac))
                        .on_click(cx.listener(move |s, _, w, cx| s.browse(path.clone(), w, cx)))
                        .child(l.parent),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .child(p.folder.display().to_string()),
            )
            .child(
                div()
                    .text_color(rgb(0x655b78))
                    .child(if p.mode == ExportPdf {
                        "PDF"
                    } else {
                        "TXT · RTF"
                    }),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .text_size(px(13.))
            .pb(px(14.))
            .child(header)
            .when(len == 0, |d| {
                d.child(
                    div()
                        .px(px(22.))
                        .py(px(14.))
                        .text_color(rgb(0x655b78))
                        .child(if p.items.is_none() {
                            l.loading
                        } else if self.error.is_some() {
                            ""
                        } else {
                            l.empty
                        }),
                )
            })
            .when(len > 0, |d| {
                d.child(
                    uniform_list(
                        "paths",
                        len,
                        cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                            let Some(p) = &s.field else { return vec![] };
                            let Some(items) = &p.items else { return vec![] };
                            range
                                .filter_map(|i| items.get(i).map(|item| s.file_row(p, i, item, cx)))
                                .collect()
                        }),
                    )
                    .w_full()
                    .track_scroll(&p.scroll)
                    .flex_1(),
                )
            })
    }
}

#[::core::prelude::v1::test]
fn only_visible_documents_and_folders() {
    let home = std::env::temp_dir().join(format!("trazo-picker-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    fs::create_dir(home.join("Viajes")).unwrap();
    for name in [
        "b.rtf",
        "A.TXT",
        ".secret.txt",
        "video.mov",
        "bad\nname.txt",
    ] {
        fs::write(home.join(name), "").unwrap();
    }
    let items = listing(&home, false).unwrap();
    assert_eq!(
        items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
        ["Viajes", "A.TXT", "b.rtf"]
    );
    assert!(items[0].folder);
    fs::write(home.join("report.PDF"), "").unwrap();
    assert_eq!(listing(&home, true).unwrap()[1].name, "report.PDF");
    assert!(listing(&home.join("missing"), false).is_err());
    fs::remove_dir_all(home).unwrap();
}
