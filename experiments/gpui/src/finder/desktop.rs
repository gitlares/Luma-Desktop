//! Icons for `~/Desktop`, on a shell surface under every window. The surface
//! exists only while there is something to show, and redraws only on change.
use super::*;

const CELL: (f32, f32) = (100., 96.);

pub struct Desktop {
    folder: PathBuf,
    items: Vec<Shown>,
    selected: Option<PathBuf>,
    menu: Option<(Point<Pixels>, PathBuf)>,
}

/// An item and, for a link to an installed application, that application.
#[derive(Clone)]
struct Shown {
    item: Item,
    app: Option<applications::Entry>,
}

/// Names in order, hidden files left out.
fn read(folder: &Path) -> Vec<Shown> {
    let mut items = files::list(folder, false).unwrap_or_default();
    items.sort_by_key(|i| i.name.to_lowercase());
    let mut catalog = None;
    items
        .into_iter()
        .map(|item| {
            let app = installed_target(&item.path).and_then(|target| {
                catalog
                    .get_or_insert_with(applications::installed)
                    .iter()
                    .find(|a| a.file.canonicalize().is_ok_and(|f| f == target))
                    .cloned()
            });
            Shown { item, app }
        })
        .collect()
}

/// Only a link into the application folders counts. A launcher file that is
/// merely lying on the Desktop is never run.
fn installed_target(path: &Path) -> Option<PathBuf> {
    if path.extension()? != "desktop" || !path.is_symlink() {
        return None;
    }
    let target = path.canonicalize().ok()?;
    applications::roots()
        .iter()
        .any(|root| root.canonicalize().is_ok_and(|r| target.starts_with(r)))
        .then_some(target)
}

fn desktop_folder() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    files::user_folders(&home)
        .into_iter()
        .find(|p| p.file_name().is_some_and(|n| n == "Desktop"))
        .unwrap_or_else(|| home.join("Desktop"))
}

/// Put a link to a dropped application on the Desktop.
pub fn place(file: PathBuf, cx: &mut Context<Desk>) {
    cx.background_executor()
        .spawn(async move {
            let Some(name) = file.file_name() else { return };
            let link = desktop_folder().join(name);
            if !ops::exists(&link)
                && let Err(e) = std::os::unix::fs::symlink(&file, link)
            {
                eprintln!("Desktop icons: {e}");
            }
        })
        .detach();
}

/// Columns fill downwards from the top right corner, as on a Mac.
fn position(index: usize, width: f32, height: f32) -> (f32, f32) {
    let rows = ((height - 8.) / CELL.1).max(1.) as usize;
    let (column, row) = (index / rows, index % rows);
    (
        width - (column + 1) as f32 * CELL.0 - 4.,
        8. + row as f32 * CELL.1,
    )
}

fn options() -> WindowOptions {
    let mut options = layer("luma-desktop", Anchor::all(), 1280., 800.);
    if let WindowKind::LayerShell(ref mut shell) = options.kind {
        shell.layer = Layer::Bottom;
        // Stay clear of the menu bar and the Dock.
        shell.exclusive_zone = Some(px(0.));
    }
    options.window_background = WindowBackgroundAppearance::Transparent;
    options
}

/// Show the icons and keep them current.
pub fn watch(cx: &mut App) {
    if let Some(home) = std::env::var_os("HOME") {
        super::files::create_user_folders(home.as_ref());
    }
    let folder = desktop_folder();
    // The system can run out of watchers. Then look every few seconds.
    let changes = luma_app::watch(&folder)
        .inspect_err(|e| eprintln!("Desktop icons, checking on a timer instead: {e}"))
        .ok();
    cx.spawn(async move |cx| {
        let mut window: Option<WindowHandle<Desktop>> = None;
        let mut seen = None;
        loop {
            let from = folder.clone();
            let items = cx
                .background_executor()
                .spawn(async move { read(&from) })
                .await;
            let names: Vec<_> = items
                .iter()
                .map(|s| (s.item.path.clone(), s.item.modified))
                .collect();
            if seen.as_ref() == Some(&names) {
                // Nothing to redraw.
            } else if items.is_empty() {
                if let Some(open) = window.take() {
                    let _ = open.update(cx, |_, w, _| w.remove_window());
                }
            } else if let Some(open) = &window {
                let _ = open.update(cx, |desktop, _, cx| {
                    desktop.items = items;
                    desktop.menu = None;
                    cx.notify();
                });
            } else {
                let folder = folder.clone();
                let opening = cx.update(|cx| {
                    cx.open_window(options(), |_, cx| {
                        cx.new(|_| Desktop {
                            folder,
                            items,
                            selected: None,
                            menu: None,
                        })
                    })
                });
                window = opening
                    .await
                    .inspect_err(|e| eprintln!("Desktop icons: {e}"))
                    .ok();
            }
            seen = Some(names);
            match &changes {
                Some(changes) => {
                    if changes.recv().await.is_err() {
                        break;
                    }
                }
                None => {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(3))
                        .await
                }
            }
        }
    })
    .detach();
}

impl Desktop {
    /// Folders open in Files. Launcher files are never run from here.
    fn open(&self, path: PathBuf, cx: &mut Context<Self>) {
        if let Some(app) = self
            .items
            .iter()
            .find(|s| s.item.path == path)
            .and_then(|s| s.app.as_ref())
        {
            let file = app.file.clone();
            cx.background_executor()
                .spawn(async move {
                    applications::launch(file);
                })
                .detach();
            return;
        }
        cx.background_executor()
            .spawn(async move {
                let mut command = if path.is_dir() {
                    let Ok(luma) = std::env::current_exe() else {
                        return;
                    };
                    let mut command = std::process::Command::new(luma);
                    command.arg("--finder");
                    command
                } else if path.extension().is_some_and(|e| e == "desktop") {
                    return;
                } else {
                    let mut command = std::process::Command::new("gio");
                    command.arg("open");
                    command
                };
                let _ = command
                    .arg(path)
                    .stdin(std::process::Stdio::null())
                    .status();
            })
            .detach();
    }

    /// The watcher refreshes the icons; Files can put the item back.
    fn trash(&self, path: PathBuf, cx: &mut Context<Self>) {
        let home = self.folder.parent().map(Path::to_owned).unwrap_or_default();
        cx.background_executor()
            .spawn(async move {
                let trash = files::trash_for(&home);
                for error in ops::apply(Change::Trash(vec![path]), &trash).errors {
                    eprintln!("Desktop icons: {error}");
                }
            })
            .detach();
    }

    fn icon(
        &self,
        index: usize,
        shown: &Shown,
        at: (f32, f32),
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let item = &shown.item;
        let picture = item.family() == files::Family::Image && item.size < 4_000_000;
        let face = if let Some(app) = &shown.app {
            app.face(52.).into_any_element()
        } else if picture {
            img(item.path.clone())
                .size(px(48.))
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else if item.folder {
            view::glyph(view::FOLDER, 52., rgb(0x24a4ee)).into_any_element()
        } else {
            view::glyph(view::FILE, 46., rgb(0xffffff)).into_any_element()
        };
        let chosen = self.selected.as_ref() == Some(&item.path);
        let (path, menu) = (item.path.clone(), item.path.clone());
        div()
            .id(("desktop-item", index))
            .absolute()
            .left(px(at.0))
            .top(px(at.1))
            .w(px(CELL.0))
            .h(px(CELL.1))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3.))
            .child(face)
            .child(
                div()
                    .max_w(px(CELL.0 - 4.))
                    .px(px(5.))
                    .rounded(px(4.))
                    .bg(if chosen {
                        rgb(0x0a7aff)
                    } else {
                        rgba(0x00000080)
                    })
                    .text_color(rgb(0xffffff))
                    .text_size(px(12.))
                    .truncate()
                    .child(
                        shown
                            .app
                            .as_ref()
                            .map_or_else(|| item.name.clone(), |a| a.name.clone()),
                    ),
            )
            .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                cx.stop_propagation();
                s.menu = None;
                s.selected = Some(path.clone());
                if e.click_count() == 2 {
                    s.open(path.clone(), cx);
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.selected = Some(menu.clone());
                    s.menu = Some((e.position, menu.clone()));
                    cx.notify();
                }),
            )
    }

    fn menu(&self, at: Point<Pixels>, path: &Path, w: f32, cx: &Context<Self>) -> Div {
        let t = &ui().files;
        let row = |id: &'static str, label: &str, trash: bool| {
            let path = path.to_owned();
            div()
                .id(id)
                .px(px(12.))
                .h(px(24.))
                .flex()
                .items_center()
                .hover(|s| s.bg(rgb(0x0a7aff)).text_color(rgb(0xffffff)))
                .child(label.to_owned())
                .on_click(cx.listener(move |s, _, _, cx| {
                    cx.stop_propagation();
                    s.menu = None;
                    if trash {
                        s.trash(path.clone(), cx);
                    } else {
                        s.open(path.clone(), cx);
                    }
                    cx.notify();
                }))
        };
        div()
            .absolute()
            .left(px(f32::from(at.x).min(w - 190.)))
            .top(at.y)
            .w(px(180.))
            .py(px(5.))
            .rounded(px(8.))
            .bg(rgb(0xf4f4f6))
            .text_color(rgb(0x1d1d1f))
            .text_size(px(13.))
            .shadow_lg()
            .child(row("desktop-open", &t.open, false))
            .child(row("desktop-trash", &t.move_to_trash, true))
    }
}

impl Render for Desktop {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = w.viewport_size();
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let mut root = div()
            .id("desktop")
            .size_full()
            .relative()
            .on_click(cx.listener(|s, _, _, cx| {
                s.selected = None;
                s.menu = None;
                cx.notify();
            }));
        for (index, item) in self.items.iter().enumerate() {
            root = root.child(self.icon(index, item, position(index, width, height), cx));
        }
        if let Some((at, path)) = &self.menu {
            root = root.child(self.menu(*at, path, width, cx));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    // Not a glob: GPUI exports its own `test` attribute.
    use super::position;

    #[test]
    fn icons_fill_columns_from_the_right() {
        assert_eq!(position(0, 1000., 300.), (896., 8.));
        assert_eq!(position(2, 1000., 300.), (896., 200.));
        assert_eq!(position(3, 1000., 300.), (796., 8.));
    }
}
