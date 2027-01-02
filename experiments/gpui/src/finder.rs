//! Read-only Finder prototype. Keep directory and preview I/O off the UI thread.
use super::*;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
const FOLDER: &[u8] = include_bytes!("../../../assets/brand/folder-symbolic.svg");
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
    prefs: settings::Preferences,
    colors: settings::Colors,
    focus: FocusHandle,
    home: PathBuf,
    dir: PathBuf,
    items: Vec<Item>,
    apps: Option<Vec<applications::Entry>>,
    failed: bool,
    selected: usize,
    message: Option<&'static str>,
    preview: Option<String>,
    revision: u64,
    scroll: UniformListScrollHandle,
}
pub fn run() {
    let Ok(args) = luma_app::paths(std::env::args_os().skip(2)) else {
        return;
    };
    let owner = match luma_app::activate("org.luma.Finder", &args) {
        Ok(Some(owner)) => owner,
        Ok(None) => return,
        Err(e) => {
            eprintln!("Finder: {e}");
            return;
        }
    };
    gpui_platform::application().run(move |cx: &mut App| {
        finish_startup(cx);
        owner.listen(cx, dispatch);
        dispatch(args, cx);
    })
}
fn dispatch(args: luma_app::Request, cx: &mut App) {
    if args.is_empty() {
        open_window(None, cx)
    }
    for path in args {
        open_window((path != "--new").then(|| path.into()), cx)
    }
}
fn open_window(path: Option<PathBuf>, cx: &mut App) {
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
        move |w, cx| {
            w.set_window_title(&ui().finder);
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                let home = std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_default();
                let prefs = settings::Preferences::load();
                cx.observe_window_activation(w, |s: &mut Finder, w, cx| {
                    if w.is_window_active() {
                        s.prefs = settings::Preferences::load();
                    }
                    cx.notify();
                })
                .detach();
                let mut view = Finder {
                    colors: prefs.colors(w),
                    prefs,
                    focus,
                    home: home.clone(),
                    dir: home.clone(),
                    items: vec![],
                    apps: None,
                    failed: false,
                    selected: 0,
                    preview: None,
                    message: None,
                    revision: 0,
                    scroll: Default::default(),
                };
                view.open(path.unwrap_or(home), cx);
                view
            })
        },
    )
    .detach_and_log_err(cx);
}
impl Finder {
    fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.revision += 1;
        let revision = self.revision;
        self.apps = None;
        self.failed = false;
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
    fn applications(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        let rev = self.revision;
        self.items.clear();
        self.preview = None;
        self.selected = 0;
        self.scroll = Default::default();
        self.message = Some(&ui().loading);
        self.apps = Some(vec![]);
        self.failed = false;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let apps = cx
                .background_executor()
                .spawn(async { applications::installed() })
                .await;
            let _ = view.update(cx, |s, cx| {
                if s.revision == rev {
                    s.message = apps.is_empty().then_some(ui().no_results.as_str());
                    s.apps = Some(apps);
                    cx.notify();
                }
            });
        })
        .detach()
    }
    fn app_row(&self, index: usize, cx: &Context<Self>) -> Div {
        let apps = self.apps.as_ref().unwrap();
        let mut tiles = row().h(px(110.)).gap(px(5.));
        for i in index * 5..(index * 5 + 5).min(apps.len()) {
            let app = &apps[i];
            let face = app.face(58.);
            let selected = self.selected == i;
            tiles = tiles.child(
                div()
                    .id(("app", i))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .w(px(119.))
                    .h(px(105.))
                    .rounded(px(11.))
                    .gap(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0xf5f6fa)))
                    .child(face)
                    .child(
                        div()
                            .px(px(5.))
                            .max_w(px(117.))
                            .max_h(px(32.))
                            .overflow_hidden()
                            .text_center()
                            .line_height(px(16.))
                            .rounded(px(5.))
                            .text_size(px(13.))
                            .when(selected, |s| s.bg(rgb(0x1075ea)).text_color(white()))
                            .child(app.name.clone()),
                    )
                    .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                        s.selected = i;
                        s.failed = false;
                        if e.click_count() == 2 {
                            s.activate(cx)
                        }
                        cx.notify()
                    })),
            );
        }
        tiles
    }
    fn up(&mut self, cx: &mut Context<Self>) {
        if self.apps.is_some() {
            self.open(self.home.clone(), cx);
            return;
        }
        if self.dir != self.home
            && let Some(parent) = self.dir.parent()
        {
            self.open(parent.to_owned(), cx)
        }
    }
    fn activate(&mut self, cx: &mut Context<Self>) {
        if let Some(apps) = &self.apps {
            let Some(entry) = apps.get(self.selected) else {
                return;
            };
            let path = entry.file.clone();
            let revision = self.revision;
            self.failed = false;
            cx.spawn(async move |view, cx| {
                let ok = cx
                    .background_executor()
                    .spawn(async move { applications::launch(path) })
                    .await;
                let _ = view.update(cx, |s, cx| {
                    if revision == s.revision {
                        s.failed = !ok;
                        cx.notify()
                    }
                });
            })
            .detach();
            return;
        }
        if self.message.is_some() {
            return;
        }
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
            (true, "a") if k.modifiers.shift => self.applications(cx),
            (false, "left" | "right" | "up" | "down") if self.apps.is_some() => {
                let delta = match k.key.as_str() {
                    "left" => -1,
                    "right" => 1,
                    "up" => -5,
                    _ => 5,
                };
                let count = self.apps.as_ref().unwrap().len();
                if let Some(i) = self
                    .selected
                    .checked_add_signed(delta)
                    .filter(|&i| i < count)
                {
                    self.selected = i;
                    self.scroll.scroll_to_item(i / 5, ScrollStrategy::Center);
                    cx.notify()
                }
            }
            (false, "escape") if self.apps.is_some() => self.up(cx),
            (true, "down" | "o") | (false, "enter") => self.activate(cx),
            (false, "space") if self.items.get(self.selected).is_some_and(|i| !i.folder) => {
                self.activate(cx)
            }
            (false, "escape") if self.preview.is_some() => {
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
            .h(px(22.))
            .px(px(10.))
            .gap(px(8.))
            .text_size(px(13.))
            .when(selected, |d| d.bg(self.colors.accent).text_color(white()))
            .when(!selected && i % 2 == 1, |d| d.bg(self.colors.card))
            .child(
                svg()
                    .data(if item.folder { FOLDER } else { FILE })
                    .size(px(16.))
                    .text_color(if selected {
                        white()
                    } else {
                        rgb(if item.folder { 0x24a4ee } else { MUTED }).into()
                    }),
            )
            .w_full()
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
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.colors = self.prefs.colors(w);
        let colors = self.colors;
        let title = if self.apps.is_some() {
            ui().applications.clone()
        } else if self.preview.is_some() {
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
            .w(px(surfaces::FINDER as f32))
            .rounded_l(px(17.))
            .bg(colors.side)
            .child(chrome::lights(w,None))
            .child(
                strong()
                    .text_color(self.colors.muted)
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
                    .when(self.apps.is_none() && self.dir == self.home, |d| {
                        d.bg(colors.selection)
                    })
                    .child(svg().data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M1 9 10 1l9 8m-16-2v11h5v-6h4v6h5V7" fill="none" stroke="black" stroke-width="1.6" stroke-linejoin="round"/></svg>"# as &[u8]).size(px(18.)).text_color(colors.accent))
                    .child(ui().home.as_str())
                    .on_click(cx.listener(|s, _, _, cx| s.open(s.home.clone(), cx))),
            );
        let side=side.child(row().id("applications").mx(px(10.)).px(px(9.)).gap(px(8.)).h(px(35.)).rounded(px(8.)).cursor_pointer()
            .when(self.apps.is_some(),|d|d.bg(colors.selection))
            .child(svg().data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2" y="2" width="9" height="9" rx="3"/><rect x="13" y="2" width="9" height="9" rx="3"/><rect x="2" y="13" width="9" height="9" rx="3"/><rect x="13" y="13" width="9" height="9" rx="3"/></svg>"# as &[u8]).size(px(22.)).text_color(colors.accent))
            .child(ui().applications.as_str()).on_click(cx.listener(|s,_,_,cx|s.applications(cx))));
        let selected = self.apps.as_ref().and_then(|apps| apps.get(self.selected));
        let header = row()
            .h(px(52.))
            .flex_none()
            .border_b_1()
            .border_color(colors.line)
            .px(px(16.))
            .gap(px(14.))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
            .child(
                chrome::capsule()
                    .w(px(36.))
                    .id("back")
                    .text_size(px(25.))
                    .cursor_pointer()
                    .child(chrome::arrow(
                        false,
                        self.apps.is_some() || self.dir != self.home || self.preview.is_some(),
                    ))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|s, _, _, cx| {
                        if s.preview.is_some() {
                            s.activate(cx)
                        } else {
                            s.up(cx)
                        }
                    })),
            )
            .child(strong().text_size(px(15.)).flex_1().truncate().child(title))
            .when_some(selected, |d, a| {
                d.child(
                    div()
                        .max_w(px(348.))
                        .truncate()
                        .text_color(self.colors.muted)
                        .text_size(px(13.))
                        .child(a.name.clone()),
                )
            })
            .when(
                self.items.get(self.selected).is_some_and(|i| !i.folder),
                |d| {
                    d.child(
                        chrome::capsule()
                            .px(px(12.))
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
            .bg(colors.paper)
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
            pane = pane.child(div().p(px(20.)).text_color(self.colors.muted).child(msg))
        } else if let Some(apps) = &self.apps {
            pane = pane.child(
                uniform_list(
                    "applications-grid",
                    apps.len().div_ceil(5),
                    cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        range.map(|i| s.app_row(i, cx)).collect()
                    }),
                )
                .track_scroll(&self.scroll)
                .mx(px(15.))
                .flex_1(),
            );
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
                .w_full()
                .mt(px(4.))
                .flex_1(),
            )
        }
        base()
            .text_color(colors.ink)
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .flex()
            .rounded(px(17.))
            .overflow_hidden()
            .child(side)
            .child(
                pane.child(
                    div()
                        .p(px(10.))
                        .text_size(px(12.))
                        .text_color(self.colors.muted)
                        .child(if self.failed {
                            ui().launch_failed.as_str()
                        } else if self.apps.is_some() {
                            ui().open_application.as_str()
                        } else {
                            ui().space_preview.as_str()
                        }),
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
