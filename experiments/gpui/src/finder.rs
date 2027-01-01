//! Read-only Finder prototype. Keep directory and preview I/O off the UI thread.
use super::*;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
const FOLDER: &[u8] = include_bytes!("../../../assets/brand/finder.svg");
const FILE:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="black" stroke-width="1.6" fill="none" stroke-linejoin="round"><path d="M5 2h9l5 5v15H5ZM14 2v6h5M8 12h8m-8 4h6"/></svg>"#;

struct Item {
    path: PathBuf,
    name: String,
    folder: bool,
}
fn list(dir: &Path) -> io::Result<Vec<Item>> {
    let mut items = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_file() || kind.is_dir() {
            items.push(Item {
                path: entry.path(),
                name,
                folder: kind.is_dir(),
            });
        }
    }
    items.sort_by_cached_key(|i| (!i.folder, i.name.to_lowercase()));
    Ok(items)
}
fn excerpt(path: &Path) -> Option<String> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(8192)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

struct Finder {
    focus: FocusHandle,
    home: PathBuf,
    dir: PathBuf,
    items: Vec<Item>,
    selected: usize,
    message: Option<&'static str>,
    preview: Option<String>,
    revision: u64,
    scroll: UniformListScrollHandle,
}
pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        finish_startup(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(
            WindowOptions {
                app_id: Some("org.luma.Finder".into()),
                titlebar: None,
                window_background: WindowBackgroundAppearance::Transparent,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(842.), px(528.)),
                    cx,
                ))),
                ..Default::default()
            },
            |w, cx| {
                w.set_window_title(&ui().finder);
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    w.focus(&focus, cx);
                    let home = std::env::var_os("HOME")
                        .map(PathBuf::from)
                        .unwrap_or_default();
                    let mut view = Finder {
                        focus,
                        home: home.clone(),
                        dir: home.clone(),
                        items: vec![],
                        selected: 0,
                        preview: None,
                        message: None,
                        revision: 0,
                        scroll: Default::default(),
                    };
                    view.open(home, cx);
                    view
                })
            },
        )
        .detach_and_log_err(cx);
    })
}
impl Finder {
    fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.revision += 1;
        let revision = self.revision;
        self.dir = path.clone();
        self.preview = None;
        self.items.clear();
        self.message = Some(&ui().loading);
        self.selected = 0;
        self.scroll = Default::default();
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { list(&path) })
                .await;
            let _ = view.update(cx, |s, cx| {
                if revision != s.revision {
                    return;
                }
                s.message = match result {
                    Ok(items) if items.is_empty() => Some(&ui().empty_folder),
                    Ok(items) => {
                        s.items = items;
                        None
                    }
                    Err(_) => Some(&ui().unreadable),
                };
                cx.notify()
            });
        })
        .detach()
    }
    fn up(&mut self, cx: &mut Context<Self>) {
        if self.dir != self.home
            && let Some(parent) = self.dir.parent()
        {
            self.open(parent.to_owned(), cx)
        }
    }
    fn activate(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        if self.preview.take().is_some() {
            cx.notify();
            return;
        }
        let Some(item) = self.items.get(self.selected) else {
            return;
        };
        let path = item.path.clone();
        if item.folder {
            self.open(path, cx);
            return;
        }
        let revision = self.revision;
        self.preview = Some(String::new());
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { excerpt(&path) })
                .await;
            let _ = view.update(cx, |s, cx| {
                if revision == s.revision {
                    s.preview = Some(result.unwrap_or_else(|| ui().no_preview.clone()));
                    cx.notify()
                }
            });
        })
        .detach()
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        match (k.modifiers.platform, k.key.as_str()) {
            (true, "w" | "q") => w.remove_window(),
            (true, "up") => self.up(cx),
            (true, "down" | "o") | (false, "enter") => self.activate(cx),
            (false, "space") if self.items.get(self.selected).is_some_and(|i| !i.folder) => {
                self.activate(cx)
            }
            (false, "escape") => {
                self.revision += 1;
                self.preview = None;
                cx.notify()
            }
            (false, "up" | "down") if !self.items.is_empty() => {
                self.selected = if k.key == "up" {
                    self.selected.saturating_sub(1)
                } else {
                    (self.selected + 1).min(self.items.len() - 1)
                };
                self.scroll
                    .scroll_to_item(self.selected, ScrollStrategy::Center);
                if self.preview.take().is_some() && !self.items[self.selected].folder {
                    self.activate(cx)
                }
                cx.notify()
            }
            _ => {}
        }
    }
    fn entry(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let item = &self.items[i];
        let selected = i == self.selected;
        row()
            .id(("entry", i))
            .h(px(34.))
            .px(px(10.))
            .gap(px(8.))
            .rounded(px(7.))
            .when(selected, |d| d.bg(rgb(0x1678ed)).text_color(white()))
            .when(!selected && i % 2 == 1, |d| d.bg(rgb(0xf4f5f8)))
            .child(
                svg()
                    .data(if item.folder { FOLDER } else { FILE })
                    .size(px(23.))
                    .text_color(if selected {
                        white()
                    } else {
                        rgb(if item.folder { 0x24a4ee } else { MUTED }).into()
                    }),
            )
            .child(div().flex_1().truncate().child(item.name.clone()))
            .when(item.folder, |d| d.child("›"))
            .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                s.selected = i;
                if e.click_count() == 2 {
                    s.activate(cx)
                }
                cx.notify();
            }))
    }
}
impl Render for Finder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.preview.is_some() {
            self.items[self.selected].name.clone()
        } else if self.dir == self.home {
            ui().home.clone()
        } else {
            self.dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        let side = div()
            .h_full()
            .w(px(188.))
            .rounded_l(px(17.))
            .bg(rgb(0xeeeef7))
            .child(settings::traffic_lights())
            .child(
                strong()
                    .text_color(rgb(MUTED))
                    .text_size(px(12.))
                    .m(px(16.))
                    .child(ui().favorites.as_str()),
            )
            .child(
                row()
                    .id("home")
                    .mx(px(10.))
                    .px(px(9.))
                    .gap(px(8.))
                    .h(px(35.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(self.dir == self.home, |d| d.bg(rgb(0xdedeea)))
                    .child(dock::icon_for('F', 23.))
                    .child(ui().home.as_str())
                    .on_click(cx.listener(|s, _, _, cx| s.open(s.home.clone(), cx))),
            );
        let header = row()
            .h(px(56.))
            .px(px(16.))
            .gap(px(14.))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
            .child(
                div()
                    .id("back")
                    .text_size(px(25.))
                    .cursor_pointer()
                    .child("‹")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|s, _, _, cx| {
                        if s.preview.is_some() {
                            s.activate(cx)
                        } else {
                            s.up(cx)
                        }
                    })),
            )
            .child(strong().flex_1().truncate().child(title))
            .when(
                self.items.get(self.selected).is_some_and(|i| !i.folder),
                |d| {
                    d.child(
                        div()
                            .id("look")
                            .cursor_pointer()
                            .text_color(rgb(0x0878ea))
                            .child(ui().quick_look.as_str())
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|s, _, _, cx| s.activate(cx))),
                    )
                },
            );
        let mut pane = div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .rounded_r(px(17.))
            .bg(white())
            .child(header);
        if let Some(text) = &self.preview {
            pane = pane.child(
                div()
                    .id("preview")
                    .p(px(22.))
                    .flex_1()
                    .overflow_y_scroll()
                    .child(text.clone()),
            )
        } else if let Some(msg) = self.message {
            pane = pane.child(div().p(px(20.)).text_color(rgb(MUTED)).child(msg))
        } else {
            pane = pane.child(
                uniform_list(
                    "files",
                    self.items.len(),
                    cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        range.map(|i| s.entry(i, cx)).collect()
                    }),
                )
                .track_scroll(&self.scroll)
                .mx(px(12.))
                .flex_1(),
            )
        }
        base()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .flex()
            .rounded(px(17.))
            .overflow_hidden()
            .text_size(px(15.))
            .child(side)
            .child(
                pane.child(
                    div()
                        .p(px(10.))
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(ui().space_preview.as_str()),
                ),
            )
    }
}

#[::core::prelude::v1::test]
fn only_preview_regular_text() {
    assert!(excerpt(Path::new(".")).is_none());
    assert!(
        excerpt(Path::new("Cargo.toml"))
            .unwrap()
            .contains("luma-gpui")
    );
}
