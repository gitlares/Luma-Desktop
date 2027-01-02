//! Luma Finder. Every action is a `Command`, so keys, buttons, context menus
//! and drags share one path. Directory and file I/O stays off the UI thread.
pub mod desktop;
mod extra;
mod field;
pub(crate) mod files;
mod ops;
mod options;
mod sheets;
mod view;

use super::*;
use extra::{Batch, Style, Tag};
use luma_ui::name_field::Field;
use files::{Filter, Group, Item, Mode, Query, Sort};
use ops::{Change, Conflict, Outcome};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering::Relaxed},
    time::{Duration, Instant, SystemTime},
};

const SIDEBAR: f32 = surfaces::FINDER as f32;

#[derive(Clone, PartialEq, Debug)]
enum Place {
    Folder(PathBuf),
    Applications,
    Trash,
    Recents,
    Tag(Tag),
}

struct Tab {
    place: Place,
    back: Vec<Place>,
    forward: Vec<Place>,
}

impl Tab {
    fn new(place: Place) -> Self {
        Self {
            place,
            back: vec![],
            forward: vec![],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Command {
    Open,
    QuickLook,
    Info,
    NewFolder,
    Rename,
    Duplicate,
    MoveToTrash,
    PutBack,
    DeleteNow,
    EmptyTrash,
    Copy,
    Paste,
    MovePaste,
    SelectAll,
    Undo,
    Redo,
    Find,
    Back,
    Forward,
    Up,
    Home,
    Applications,
    Desktop,
    Documents,
    Downloads,
    GoToFolder,
    ConnectServer,
    NewWindow,
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    View(Mode),
    SortBy(Sort),
    ToggleHidden,
    TogglePathBar,
    ToggleStatusBar,
    ToggleSidebar,
    TogglePreview,
    ViewOptions,
    GroupBy(Group),
    Recents,
    SaveSearch,
    NewSmartFolder,
    NewFolderWithSelection,
    MakeAlias,
    ShowOriginal,
    Compress,
    OpenWith,
    CopyPath,
    DeselectAll,
    AddToSidebar,
    Eject,
    Computer,
    Settings,
    CloseAll,
    ShowTabBar,
    ToggleToolbar,
    Tag(Tag),
    MoveTabToWindow,
}

/// One table for key handling and for the shortcuts shown in menus.
/// Each row is (command, shift, option, key) with Command held.
const BINDINGS: &[(Command, bool, bool, &str)] = &[
    (Command::Open, false, false, "down"),
    (Command::Open, false, false, "o"),
    (Command::QuickLook, false, false, "y"),
    (Command::Info, false, false, "i"),
    (Command::NewFolder, true, false, "n"),
    (Command::Duplicate, false, false, "d"),
    (Command::MoveToTrash, false, false, "backspace"),
    (Command::DeleteNow, false, true, "backspace"),
    (Command::EmptyTrash, true, false, "backspace"),
    (Command::Copy, false, false, "c"),
    (Command::Paste, false, false, "v"),
    (Command::MovePaste, false, true, "v"),
    (Command::SelectAll, false, false, "a"),
    (Command::Undo, false, false, "z"),
    (Command::Redo, true, false, "z"),
    (Command::Find, false, false, "f"),
    (Command::Back, false, false, "["),
    (Command::Forward, false, false, "]"),
    (Command::Up, false, false, "up"),
    (Command::Home, true, false, "h"),
    (Command::Applications, true, false, "a"),
    (Command::Desktop, true, false, "d"),
    (Command::Documents, true, false, "o"),
    (Command::Downloads, false, true, "l"),
    (Command::GoToFolder, true, false, "g"),
    (Command::ConnectServer, false, false, "k"),
    (Command::NewWindow, false, false, "n"),
    (Command::NewTab, false, false, "t"),
    (Command::CloseTab, false, false, "w"),
    (Command::NextTab, true, false, "]"),
    (Command::PreviousTab, true, false, "["),
    (Command::View(Mode::Icons), false, false, "1"),
    (Command::View(Mode::List), false, false, "2"),
    (Command::View(Mode::Columns), false, false, "3"),
    (Command::ToggleHidden, true, false, "."),
    (Command::View(Mode::Gallery), false, false, "4"),
    (Command::Recents, true, false, "f"),
    (Command::ViewOptions, false, false, "j"),
    (Command::ToggleSidebar, false, true, "s"),
    (Command::TogglePreview, true, false, "p"),
    (Command::ToggleStatusBar, false, false, "/"),
    (Command::NewSmartFolder, false, true, "n"),
    (Command::CopyPath, false, true, "c"),
    (Command::DeselectAll, false, true, "a"),
    (Command::CloseAll, false, true, "w"),
    (Command::ToggleToolbar, false, true, "t"),
    (Command::ShowTabBar, true, false, "t"),
    (Command::Computer, true, false, "c"),
    (Command::ShowOriginal, false, false, "r"),
    (Command::Eject, false, false, "e"),
    (Command::Settings, false, false, ","),
    (Command::TogglePathBar, false, true, "p"),
];

/// Chords that also hold Control.
const CONTROL_BINDINGS: &[(Command, &str)] = &[
    (Command::NewFolderWithSelection, "n"),
    (Command::MakeAlias, "a"),
    (Command::AddToSidebar, "t"),
];

impl Command {
    /// Shifted punctuation may arrive as the produced symbol.
    fn resolve(k: &Keystroke) -> Option<Self> {
        let m = k.modifiers;
        if !m.platform {
            return None;
        }
        if m.control {
            return CONTROL_BINDINGS
                .iter()
                .find(|(_, key)| *key == k.key && !m.shift && !m.alt)
                .map(|b| b.0);
        }
        let (key, shift) = match k.key.as_str() {
            ">" => (".", true),
            "{" => ("[", true),
            "?" => ("/", false),
            "}" => ("]", true),
            other => (other, m.shift),
        };
        BINDINGS
            .iter()
            .find(|(_, s, a, k)| *k == key && *s == shift && *a == m.alt)
            .map(|b| b.0)
    }
    fn label(self) -> String {
        if let Some((_, key)) = CONTROL_BINDINGS.iter().find(|b| b.0 == self) {
            return format!("⌃⌘{}", key.to_uppercase());
        }
        let Some((_, shift, alt, key)) = BINDINGS.iter().find(|b| b.0 == self) else {
            return match self {
                Self::Rename => "↩".into(),
                _ => String::new(),
            };
        };
        let key = match *key {
            "backspace" => "⌫".into(),
            "down" => "↓".into(),
            "up" => "↑".into(),
            other => other.to_uppercase(),
        };
        format!(
            "{}{}⌘{key}",
            if *alt { "⌥" } else { "" },
            if *shift { "⇧" } else { "" }
        )
    }
}

enum Sheet {
    Batch {
        paths: Vec<PathBuf>,
        names: Vec<(String, bool)>,
        /// Replace, add or format.
        mode: usize,
        fields: [Field; 2],
        focus: usize,
        before: bool,
        style: Style,
    },
    SaveSearch {
        saved: files::Saved,
        name: Field,
    },
    Extension {
        path: PathBuf,
        name: String,
    },
    OpenWith {
        path: PathBuf,
        apps: Vec<applications::Entry>,
        always: bool,
    },
    Settings,
    Conflict {
        sources: Vec<PathBuf>,
        dir: PathBuf,
        moving: bool,
        /// Sources whose name is taken and still need an answer.
        pending: Vec<PathBuf>,
        chosen: HashMap<PathBuf, Conflict>,
        all: bool,
    },
    Delete(Vec<ops::Trashed>),
    DeletePaths(Vec<PathBuf>),
    Empty,
    GoTo(Field),
    Connect(Field),
    Info {
        item: Item,
        bytes: Option<u64>,
        mode: u32,
        comment: Field,
        saved: String,
    },
    /// Several items at once.
    Summary {
        count: usize,
        bytes: Option<u64>,
    },
}

#[derive(Clone)]
enum Preview {
    Loading,
    Image(PathBuf),
    Pdf(Entity<luma_pdf::Viewer>),
    Pages(Vec<PathBuf>),
    Text(String),
    Details(String),
}

type Listing = (
    Vec<Item>,
    Vec<applications::Entry>,
    Vec<Item>,
    Option<u64>,
    bool,
);

fn arrange(items: &mut [Item], view: &files::View) {
    files::sort(items, view.sort, view.reverse);
    if view.folders_first {
        items.sort_by_key(|i| !i.folder);
    }
}

/// Expanded folders list their contents right below themselves.
fn unfold(
    items: Vec<Item>,
    depth: u8,
    view: &files::View,
    expanded: &HashSet<PathBuf>,
    out: &mut Vec<Item>,
) {
    for mut item in items {
        item.depth = depth;
        let open = view.mode == Mode::List && item.folder && expanded.contains(&item.path);
        let path = item.path.clone();
        out.push(item);
        if open && depth < 16 {
            let mut children = files::list(&path, view.hidden).unwrap_or_default();
            arrange(&mut children, view);
            unfold(children, depth + 1, view, expanded, out);
        }
    }
}

/// Everything a window shows for a place. Runs off the UI thread.
fn read_place(
    place: Place,
    query: Query,
    home: PathBuf,
    view: files::View,
    expanded: HashSet<PathBuf>,
) -> Listing {
    let mut apps = Vec::new();
    let mut parents = Vec::new();
    let mut unreadable = false;
    let mut free = None;
    let mut items: Vec<Item> = match &place {
        Place::Applications => {
            apps = applications::installed();
            apps.iter()
                .enumerate()
                .filter(|(_, a)| query.name_matches(&a.name))
                .map(|(i, a)| Item {
                    path: a.file.clone(),
                    name: a.name.clone(),
                    folder: false,
                    link: false,
                    size: 0,
                    modified: None,
                    created: None,
                    depth: 0,
                    tags: vec![],
                    trashed: None,
                    app: Some(i),
                })
                .collect()
        }
        Place::Trash => {
            let mut items = files::trash_items(&files::trash_for(&home));
            items.retain(|i| query.accepts(i));
            items
        }
        Place::Recents => {
            let mut recent = query.clone();
            recent.filters.push(Filter::Modified(files::Age::Month));
            let mut items = files::search(&home, &recent, false);
            items.retain(|i| !i.folder);
            items
        }
        Place::Tag(tag) => {
            let mut tagged = query.clone();
            tagged.filters.push(Filter::Tag(*tag));
            files::search(&home, &tagged, view.hidden)
        }
        Place::Folder(dir) => {
            free = files::available(dir);
            if view.mode == Mode::Columns
                && let Some(parent) = dir.parent().filter(|_| *dir != home)
            {
                parents = files::list(parent, view.hidden).unwrap_or_default();
                arrange(&mut parents, &view);
            }
            if query.is_empty() {
                files::list(dir, view.hidden).unwrap_or_else(|_| {
                    unreadable = true;
                    vec![]
                })
            } else {
                let root = match query.scope {
                    files::Scope::Folder => dir.clone(),
                    files::Scope::Home => home.clone(),
                    files::Scope::Computer => "/".into(),
                };
                files::search(&root, &query, view.hidden)
            }
        }
    };
    arrange(&mut items, &view);
    // Recents reads best newest first unless the person sorts otherwise.
    if place == Place::Recents && view.sort == Sort::Name {
        files::sort(&mut items, Sort::Modified, false);
    }
    if view.folder_sizes && view.mode == Mode::List {
        for item in items.iter_mut().filter(|i| i.folder) {
            item.size = tree_size(&item.path);
        }
    }
    if matches!(place, Place::Folder(_)) && query.is_empty() {
        let mut all = Vec::with_capacity(items.len());
        unfold(items, 0, &view, &expanded, &mut all);
        items = all;
    }
    (items, apps, parents, free, unreadable)
}

fn batch(mode: usize, fields: &[Field; 2], before: bool, style: Style) -> Batch {
    let (first, second) = (fields[0].text.clone(), fields[1].text.clone());
    match mode {
        0 => Batch::Replace {
            find: first,
            with: second,
        },
        1 => Batch::Add {
            text: first,
            before,
        },
        _ => Batch::Format {
            name: first,
            style,
            before,
            start: second.parse().unwrap_or(1),
        },
    }
}

fn today() -> String {
    chrono::Local::now()
        .format("%Y-%m-%d at %H.%M.%S")
        .to_string()
}

/// What a drag carries.
#[derive(Clone)]
struct Dragged(Vec<PathBuf>);

/// Which history an operation's reverse step belongs to.
#[derive(Clone, Copy)]
enum Record {
    New,
    Undoing,
    Redoing,
    Forget,
}

struct Finder {
    prefs: settings::Preferences,
    colors: settings::Colors,
    focus: FocusHandle,
    home: PathBuf,
    view: files::View,
    folders: Vec<PathBuf>,
    volumes: Vec<PathBuf>,
    tabs: Vec<Tab>,
    tab: usize,
    items: Vec<Item>,
    apps: Vec<applications::Entry>,
    /// The enclosing folder, and the selected folder, for the column view.
    parents: Vec<Item>,
    peek: Option<(PathBuf, Vec<Item>)>,
    selected: HashSet<PathBuf>,
    cursor: Option<usize>,
    anchor: usize,
    loading: bool,
    unreadable: bool,
    free: Option<u64>,
    search: Option<Field>,
    searching: bool,
    query: Query,
    /// Folders opened with a disclosure triangle in list view.
    expanded: HashSet<PathBuf>,
    options: bool,
    rename: Option<(PathBuf, Field)>,
    sheet: Option<Sheet>,
    menu: Option<(Point<Pixels>, Vec<Command>)>,
    preview: Option<Preview>,
    undo: Vec<Vec<Change>>,
    redo: Vec<Vec<Change>>,
    busy: bool,
    /// The application under a held button, to drag out of the window.
    held_app: Option<usize>,
    /// Set while a copy or move runs, so it can report and be cancelled.
    progress: Option<Arc<ops::Progress>>,
    error: Option<String>,
    typed: (String, Instant),
    revision: u64,
    scroll: UniformListScrollHandle,
    columns: usize,
}

pub fn run() {
    let Ok(args) = luma_app::paths(std::env::args_os().skip(2)) else {
        return;
    };
    let owner = match luma_app::activate("org.luma.Finder", &args) {
        Ok(Some(owner)) => owner,
        Ok(None) => return,
        Err(e) => {
            eprintln!("Files: {e}");
            return;
        }
    };
    gpui_platform::application().run(move |cx: &mut App| {
        finish_startup(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        owner.listen(cx, dispatch);
        dispatch(args, cx);
    })
}

fn dispatch(args: luma_app::Request, cx: &mut App) {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    if args.is_empty() {
        open_window(start_place(&home), cx);
    }
    for path in args {
        let place = if path == "--new" {
            start_place(&home)
        } else if files::trash_for(&home).folder().as_os_str() == path.as_os_str() {
            Place::Trash
        } else {
            Place::Folder(path.into())
        };
        open_window(place, cx);
    }
}

/// Where a new window opens, as Finder's settings say.
fn start_place(home: &Path) -> Place {
    let folder = |name: &str| {
        let path = files::user_folders(home)
            .into_iter()
            .find(|p| p.file_name().is_some_and(|n| n == name));
        Place::Folder(path.unwrap_or_else(|| home.to_owned()))
    };
    match files::View::load(home).new_window {
        files::StartAt::Home => Place::Folder(home.to_owned()),
        files::StartAt::Recents => Place::Recents,
        files::StartAt::Desktop => folder("Desktop"),
        files::StartAt::Documents => folder("Documents"),
    }
}

fn tag_name(tag: Tag) -> &'static str {
    &ui().files.tag_names[tag as usize]
}

fn open_window(place: Place, cx: &mut App) {
    cx.open_window(
        WindowOptions {
            app_id: Some("org.luma.Finder".into()),
            titlebar: None,
            window_background: WindowBackgroundAppearance::Transparent,
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(920.), px(560.)),
                cx,
            ))),
            ..Default::default()
        },
        |w, cx| {
            w.set_window_title(&ui().finder);
            let view = cx.new(|cx| Finder::new(place, w, cx));
            // The session's Command-W closes a tab while more than one is open.
            let weak = view.downgrade();
            w.on_window_should_close(cx, move |_, cx| {
                weak.update(cx, |s, cx| {
                    if s.tabs.len() > 1 {
                        s.close_tab(s.tab, cx);
                        false
                    } else {
                        true
                    }
                })
                .unwrap_or(true)
            });
            view
        },
    )
    .detach_and_log_err(cx);
}

impl Finder {
    fn new(place: Place, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let prefs = settings::Preferences::load();
        cx.observe_window_activation(w, |s: &mut Finder, w, cx| {
            if w.is_window_active() {
                s.prefs = settings::Preferences::load();
                // Other programs may have changed the folder meanwhile.
                if s.search.is_none() && s.rename.is_none() {
                    s.volumes = files::volumes();
                    s.load(s.selection(), cx);
                }
            }
            cx.notify();
        })
        .detach();
        let mut view = Finder {
            colors: prefs.colors(w),
            prefs,
            focus,
            view: files::View::load(&home),
            folders: files::user_folders(&home),
            volumes: files::volumes(),
            home,
            tabs: vec![Tab::new(place)],
            tab: 0,
            items: vec![],
            apps: vec![],
            parents: vec![],
            peek: None,
            selected: HashSet::new(),
            cursor: None,
            anchor: 0,
            loading: false,
            unreadable: false,
            free: None,
            search: None,
            searching: false,
            query: Query::default(),
            expanded: HashSet::new(),
            options: false,
            rename: None,
            sheet: None,
            menu: None,
            preview: None,
            undo: vec![],
            redo: vec![],
            busy: false,
            held_app: None,
            progress: None,
            error: None,
            typed: (String::new(), Instant::now()),
            revision: 0,
            scroll: Default::default(),
            columns: 5,
        };
        view.load(vec![], cx);
        if view.view.purge_trash {
            view.perform(
                Record::Forget,
                |trash| trash.delete(&extra::older_than(trash, 30)),
                cx,
            );
        }
        view
    }

    fn place(&self) -> &Place {
        &self.tabs[self.tab].place
    }
    fn folder(&self) -> Option<&Path> {
        match self.place() {
            Place::Folder(path) => Some(path),
            _ => None,
        }
    }
    fn title(&self, place: &Place) -> String {
        match place {
            Place::Applications => ui().applications.clone(),
            Place::Trash => ui().files.trash.clone(),
            Place::Recents => ui().files.recents.clone(),
            Place::Tag(tag) => tag_name(*tag).to_owned(),
            Place::Folder(path) if *path == self.home => ui().home.clone(),
            Place::Folder(path) => self.folder_name(path),
        }
    }
    /// The visible name of a folder, translating the well-known ones.
    fn folder_name(&self, path: &Path) -> String {
        if *path == self.home {
            return ui().home.clone();
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| ui().computer.clone());
        if path.parent() != Some(&self.home) {
            return name;
        }
        let t = &ui().files;
        match name.as_str() {
            "Desktop" => t.desktop.clone(),
            "Documents" => t.documents.clone(),
            "Downloads" => t.downloads.clone(),
            "Pictures" => t.pictures.clone(),
            "Music" => t.music.clone(),
            "Videos" => t.videos.clone(),
            _ => name,
        }
    }

    fn selection(&self) -> Vec<PathBuf> {
        self.items
            .iter()
            .filter(|i| self.selected.contains(&i.path))
            .map(|i| i.path.clone())
            .collect()
    }
    fn chosen(&self) -> Vec<&Item> {
        self.items
            .iter()
            .filter(|i| self.selected.contains(&i.path))
            .collect()
    }

    fn select_only(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected.clear();
        if let Some(item) = self.items.get(index) {
            self.selected.insert(item.path.clone());
            self.cursor = Some(index);
            self.anchor = index;
        }
        self.selection_changed(cx);
    }
    fn extend(&mut self, index: usize, cx: &mut Context<Self>) {
        let (a, b) = (self.anchor.min(index), self.anchor.max(index));
        self.selected = self.items[a..=b].iter().map(|i| i.path.clone()).collect();
        self.cursor = Some(index);
        self.selection_changed(cx);
    }
    fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        let path = self.items[index].path.clone();
        if !self.selected.remove(&path) {
            self.selected.insert(path);
            self.anchor = index;
        }
        self.cursor = Some(index);
        self.selection_changed(cx);
    }
    fn selection_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(i) = self.cursor {
            let row = if self.view.mode == Mode::Icons {
                i / self.columns
            } else {
                i
            };
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
        if self.preview.is_some() {
            self.show_preview(cx);
        }
        if matches!(self.view.mode, Mode::Columns) {
            self.load_peek(cx);
        }
        cx.notify();
    }
    fn load_peek(&mut self, cx: &mut Context<Self>) {
        let chosen = self.chosen();
        let folder = match chosen.as_slice() {
            [item] if item.folder => Some(item.path.clone()),
            _ => None,
        };
        let Some(folder) = folder else {
            self.peek = None;
            return;
        };
        let (hidden, revision) = (self.view.hidden, self.revision);
        cx.spawn(async move |view, cx| {
            let (folder, items) = cx
                .background_executor()
                .spawn(async move {
                    let mut items = files::list(&folder, hidden).unwrap_or_default();
                    files::sort(&mut items, Sort::Name, false);
                    (folder, items)
                })
                .await;
            let _ = view.update(cx, |s, cx| {
                if revision == s.revision && s.selected.contains(&folder) {
                    s.peek = Some((folder, items));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Read the current place again and restore a selection by path.
    fn load(&mut self, select: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.revision += 1;
        let revision = self.revision;
        self.loading = true;
        self.searching = false;
        self.unreadable = false;
        cx.notify();
        let place = self.place().clone();
        let folder = self.folder().map(Path::to_owned);
        self.view.enter(folder.as_deref());
        let mut query = self.query.clone();
        query.text = self
            .search
            .as_ref()
            .map(|f| f.text.clone())
            .unwrap_or_default();
        let home = self.home.clone();
        let options = self.view.clone();
        let expanded = self.expanded.clone();
        cx.spawn(async move |view, cx| {
            let (items, apps, parents, free, unreadable) = cx
                .background_executor()
                .spawn(async move { read_place(place, query, home, options, expanded) })
                .await;
            let _ = view.update(cx, |s, cx| {
                if revision != s.revision {
                    return;
                }
                s.loading = false;
                s.items = items;
                s.apps = apps;
                s.parents = parents;
                s.free = free;
                s.unreadable = unreadable;
                s.selected = select
                    .into_iter()
                    .filter(|p| s.items.iter().any(|i| i.path == *p))
                    .collect();
                s.cursor = s.items.iter().position(|i| s.selected.contains(&i.path));
                s.anchor = s.cursor.unwrap_or(0);
                s.selection_changed(cx);
            });
        })
        .detach();
    }

    fn reset_view(&mut self) {
        self.items.clear();
        self.parents.clear();
        self.peek = None;
        self.selected.clear();
        self.cursor = None;
        self.search = None;
        self.query = Query::default();
        self.expanded.clear();
        self.rename = None;
        self.preview = None;
        self.menu = None;
        self.error = None;
        self.scroll = Default::default();
    }
    fn go(&mut self, place: Place, cx: &mut Context<Self>) {
        if *self.place() == place {
            self.search = None;
            self.load(self.selection(), cx);
            return;
        }
        if let Place::Folder(path) = &place
            && *path != self.home
        {
            self.view.recent.retain(|p| p != path);
            self.view.recent.insert(0, path.clone());
            self.view.recent.truncate(6);
            self.view.save(&self.home);
        }
        let tab = &mut self.tabs[self.tab];
        tab.back.push(std::mem::replace(&mut tab.place, place));
        tab.forward.clear();
        self.reset_view();
        self.load(vec![], cx);
    }
    fn history(&mut self, forward: bool, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[self.tab];
        let (from, to) = if forward {
            (&mut tab.forward, &mut tab.back)
        } else {
            (&mut tab.back, &mut tab.forward)
        };
        let Some(place) = from.pop() else { return };
        let left = std::mem::replace(&mut tab.place, place);
        to.push(left.clone());
        self.reset_view();
        // Going back selects the folder that was just left.
        let select = match left {
            Place::Folder(path) => vec![path],
            _ => vec![],
        };
        self.load(select, cx);
    }
    fn up(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.folder().map(Path::to_owned) else {
            return;
        };
        if let Some(parent) = dir.parent() {
            self.go(Place::Folder(parent.to_owned()), cx);
            self.load(vec![dir], cx);
        }
    }
    fn switch_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        self.tab = index % self.tabs.len();
        self.reset_view();
        self.load(vec![], cx);
    }
    fn close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.tabs.len() > 1 {
            self.tabs.remove(index);
            let next = if self.tab > index {
                self.tab - 1
            } else {
                self.tab
            };
            self.switch_tab(next.min(self.tabs.len() - 1), cx);
        }
    }

    fn open_item(&mut self, item: Item, cx: &mut Context<Self>) {
        if item.folder && item.trashed.is_none() {
            self.go(Place::Folder(item.path), cx);
            return;
        }
        // Items in the Trash are previewed, never run.
        if item.trashed.is_some() {
            self.show_preview(cx);
            return;
        }
        let (path, app) = (item.path, item.app.is_some());
        let desktop = item.name.ends_with(".desktop");
        cx.spawn(async move |view, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move {
                    if app {
                        applications::launch(path)
                    } else if desktop {
                        // A stray launcher file is text until the person trusts it.
                        false
                    } else {
                        std::process::Command::new("gio")
                            .arg("open")
                            .arg(&path)
                            .stdin(std::process::Stdio::null())
                            .status()
                            .is_ok_and(|s| s.success())
                    }
                })
                .await;
            if !ok {
                let _ = view.update(cx, |s, cx| {
                    s.error = Some(ui().files.open_failed.clone());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn show_preview(&mut self, cx: &mut Context<Self>) {
        let chosen = self.chosen();
        let Some(item) = chosen.first().map(|i| (*i).clone()) else {
            self.preview = None;
            cx.notify();
            return;
        };
        if item.family() == files::Family::Pdf {
            self.preview = Some(Preview::Pdf(luma_pdf::Viewer::open(
                item.path,
                (484., 294.),
                crate::locale::language(),
                cx,
            )));
            cx.notify();
            return;
        }
        self.preview = Some(Preview::Loading);
        cx.notify();
        let revision = self.revision;
        cx.spawn(async move |view, cx| {
            let path = item.path.clone();
            let preview = cx
                .background_executor()
                .spawn(async move { preview(&item) })
                .await;
            let _ = view.update(cx, |s, cx| {
                if revision == s.revision
                    && matches!(s.preview, Some(Preview::Loading))
                    && s.selected.contains(&path)
                {
                    s.preview = Some(preview);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Run file work in the background, then record how to revert it.
    fn perform(
        &mut self,
        record: Record,
        work: impl FnOnce(&ops::Trash) -> Outcome + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        let home = self.home.clone();
        cx.notify();
        cx.spawn(async move |view, cx| {
            let mut out = cx
                .background_executor()
                .spawn(async move { work(&files::trash_for(&home)) })
                .await;
            let _ = view.update(cx, |s, cx| {
                s.busy = false;
                s.progress = None;
                // Reverting runs the newest step first.
                out.undo.reverse();
                if !out.undo.is_empty() {
                    match record {
                        Record::New => {
                            s.undo.push(out.undo);
                            s.redo.clear();
                        }
                        Record::Undoing => s.redo.push(out.undo),
                        Record::Redoing => s.undo.push(out.undo),
                        Record::Forget => {}
                    }
                }
                s.error = out.errors.first().map(|e| {
                    let more = out.errors.len() - 1;
                    let more = if more > 0 {
                        format!(" (+{more})")
                    } else {
                        String::new()
                    };
                    format!("{}: {e}{more}", ui().files.failed)
                });
                s.preview = None;
                s.load(out.created, cx);
            });
        })
        .detach();
    }

    fn revert(&mut self, redo: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let stack = if redo { &mut self.redo } else { &mut self.undo };
        let Some(changes) = stack.pop() else { return };
        let record = if redo {
            Record::Redoing
        } else {
            Record::Undoing
        };
        self.perform(
            record,
            move |trash| {
                let mut all = Outcome::default();
                for change in changes {
                    let out = ops::apply(change, trash);
                    all.undo.extend(out.undo);
                    all.created.extend(out.created);
                    all.errors.extend(out.errors);
                }
                all
            },
            cx,
        );
    }

    /// Copy or move into a folder, asking first when a name is taken.
    fn transfer(
        &mut self,
        sources: Vec<PathBuf>,
        dir: PathBuf,
        moving: bool,
        cx: &mut Context<Self>,
    ) {
        let pending = ops::conflicts(&sources, &dir);
        if !pending.is_empty() {
            self.sheet = Some(Sheet::Conflict {
                sources,
                dir,
                moving,
                pending,
                chosen: HashMap::new(),
                all: false,
            });
            cx.notify();
            return;
        }
        self.transfer_with(sources, dir, moving, HashMap::new(), cx);
    }
    fn transfer_with(
        &mut self,
        sources: Vec<PathBuf>,
        dir: PathBuf,
        moving: bool,
        chosen: HashMap<PathBuf, Conflict>,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let tag = ui().files.copy_tag.clone();
        let progress = Arc::new(ops::Progress::default());
        let report = progress.clone();
        self.perform(
            Record::New,
            move |trash| {
                // A name taken after the question was asked keeps both.
                let choose = |s: &Path| chosen.get(s).copied().unwrap_or(Conflict::KeepBoth);
                ops::transfer(&sources, &dir, moving, choose, &tag, trash, &report)
            },
            cx,
        );
        self.progress = Some(progress);
        // Redraw only while the work runs.
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let running = view.update(cx, |s, cx| {
                    cx.notify();
                    s.progress.is_some()
                });
                if !running.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// A drop moves within a volume and copies across volumes. Option copies.
    fn drop_into(&mut self, paths: Vec<PathBuf>, dir: PathBuf, copy: bool, cx: &mut Context<Self>) {
        use std::os::unix::fs::MetadataExt;
        if paths
            .iter()
            .any(|p| *p == dir || p.parent() == Some(&dir) && !copy)
        {
            return;
        }
        let device = |p: &Path| p.symlink_metadata().map(|m| m.dev()).ok();
        let moving = !copy && paths.first().and_then(|p| device(p)) == device(&dir);
        self.transfer(paths, dir, moving, cx);
    }
    fn trash_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        self.perform(
            Record::New,
            move |trash| ops::apply(Change::Trash(paths), trash),
            cx,
        );
    }

    fn copy(&self, cx: &mut Context<Self>) {
        let paths = self.selection();
        if paths.is_empty() {
            return;
        }
        let text = paths
            .iter()
            .map(|p| p.to_string_lossy())
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
    /// Files offered by another app, or a list of existing absolute paths.
    fn clipboard_files(cx: &mut Context<Self>) -> Vec<PathBuf> {
        let Some(item) = cx.read_from_clipboard() else {
            return vec![];
        };
        for entry in item.entries() {
            if let ClipboardEntry::ExternalPaths(paths) = entry {
                return paths.paths().to_vec();
            }
        }
        let text = item.text().unwrap_or_default();
        let paths: Vec<PathBuf> = text
            .lines()
            .filter(|l| !l.is_empty())
            .map(PathBuf::from)
            .collect();
        if paths.iter().all(|p| p.is_absolute() && ops::exists(p)) {
            paths
        } else {
            vec![]
        }
    }

    fn rename_start(&mut self, cx: &mut Context<Self>) {
        if self.selected.len() > 1 && self.folder().is_some() {
            self.sheet = Some(Sheet::Batch {
                paths: self.selection(),
                names: self
                    .chosen()
                    .iter()
                    .map(|i| (i.name.clone(), i.folder))
                    .collect(),
                mode: 0,
                fields: Default::default(),
                focus: 0,
                before: false,
                style: Style::Index,
            });
            cx.notify();
            return;
        }
        let chosen = self.chosen();
        if let [item] = chosen.as_slice()
            && item.app.is_none()
            && item.trashed.is_none()
        {
            self.rename = Some((
                item.path.clone(),
                Field::naming(item.name.clone(), item.folder),
            ));
            cx.notify();
        }
    }
    fn rename_commit(&mut self, cx: &mut Context<Self>) {
        let Some((path, field)) = self.rename.take() else {
            return;
        };
        if path.file_name().is_some_and(|n| n == field.text.as_str()) {
            cx.notify();
            return;
        }
        let extension = |name: &Path| name.extension().map(|e| e.to_ascii_lowercase());
        if self.view.warn_extension
            && !path.is_dir()
            && extension(&path).is_some()
            && extension(&path) != extension(Path::new(&field.text))
        {
            self.sheet = Some(Sheet::Extension {
                path,
                name: field.text,
            });
            cx.notify();
            return;
        }
        self.perform(Record::New, move |_| ops::rename(&path, &field.text), cx);
    }

    fn save_view(&mut self, cx: &mut Context<Self>) {
        let folder = self.folder().map(Path::to_owned);
        self.view.remember(folder.as_deref());
        self.view.save(&self.home);
        cx.notify();
    }

    fn enabled(&self, command: Command) -> bool {
        use self::Command::*;
        let some = !self.selected.is_empty();
        let folder = self.folder().is_some();
        let trash = *self.place() == Place::Trash;
        match command {
            Open | QuickLook | Info => some,
            NewFolder | Paste | MovePaste => folder && self.search.is_none(),
            Rename => some && folder,
            Duplicate | MoveToTrash => some && folder,
            Copy => some && !matches!(self.place(), Place::Applications),
            PutBack => some && trash,
            DeleteNow => some && (folder || trash),
            EmptyTrash => trash && !self.items.is_empty(),
            Undo => !self.undo.is_empty(),
            Redo => !self.redo.is_empty(),
            Back => !self.tabs[self.tab].back.is_empty(),
            Forward => !self.tabs[self.tab].forward.is_empty(),
            Up => self.folder().is_some_and(|d| d.parent().is_some()),
            SaveSearch => folder && self.searching_for_something(),
            NewFolderWithSelection | MakeAlias | Compress => some && folder,
            OpenWith => {
                self.chosen()
                    .first()
                    .is_some_and(|i| !i.folder && i.app.is_none() && i.trashed.is_none())
                    && self.selected.len() == 1
            }
            ShowOriginal => self.chosen().first().is_some_and(|i| i.link),
            CopyPath | Tag(_) => {
                some && !matches!(self.place(), Place::Applications | Place::Trash)
            }
            DeselectAll => some,
            AddToSidebar => self.chosen().first().is_some_and(|i| i.folder) || folder && !some,
            Eject => self
                .folder()
                .is_some_and(|d| self.volumes.iter().any(|v| d.starts_with(v))),
            MoveTabToWindow => self.tabs.len() > 1,
            _ => true,
        }
    }

    fn run(&mut self, command: Command, w: &mut Window, cx: &mut Context<Self>) {
        use self::Command::*;
        self.menu = None;
        if !self.enabled(command) {
            cx.notify();
            return;
        }
        match command {
            Open => {
                let chosen: Vec<Item> = self.chosen().into_iter().cloned().collect();
                let many = chosen.len() > 1;
                for item in chosen {
                    // Several folders open as tabs, so none is lost.
                    if many && item.folder && item.trashed.is_none() {
                        self.tabs.push(Tab::new(Place::Folder(item.path)));
                    } else {
                        self.open_item(item, cx);
                    }
                }
            }
            QuickLook => {
                if self.preview.take().is_none() {
                    self.show_preview(cx);
                }
            }
            Info => {
                use std::os::unix::fs::MetadataExt;
                let chosen = self.chosen();
                let Some(item) = chosen.first().map(|i| (*i).clone()) else {
                    return;
                };
                // Several items get one summary, as Control-Command-I does on a Mac.
                let paths: Vec<PathBuf> = chosen.iter().map(|i| i.path.clone()).collect();
                let count = paths.len();
                let mode = item.path.metadata().map(|m| m.mode()).unwrap_or(0);
                let path = item.path.clone();
                let bytes = (count == 1 && !item.folder).then_some(item.size);
                let walk = bytes.is_none();
                self.sheet = Some(if count > 1 {
                    Sheet::Summary { count, bytes: None }
                } else {
                    Sheet::Info {
                        item,
                        bytes,
                        mode,
                        comment: Field::naming(String::new(), true),
                        saved: String::new(),
                    }
                });
                let revision = self.revision;
                cx.spawn(async move |view, cx| {
                    let (total, note) = cx
                        .background_executor()
                        .spawn(async move {
                            let total = walk.then(|| paths.iter().map(|p| total_size(p)).sum());
                            (total, extra::comment(&path))
                        })
                        .await;
                    let _ = view.update(cx, |s, cx| {
                        if revision != s.revision {
                            return;
                        }
                        match &mut s.sheet {
                            Some(Sheet::Info {
                                bytes,
                                comment,
                                saved,
                                ..
                            }) => {
                                *bytes = total.or(*bytes);
                                // Never replace what the person already typed.
                                if comment.text.is_empty() {
                                    *comment = Field::naming(note.clone(), true);
                                    *saved = note;
                                }
                            }
                            Some(Sheet::Summary { bytes, .. }) => *bytes = total,
                            _ => return,
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            NewFolder => {
                let dir = self.folder().unwrap().to_owned();
                let name = ui().files.untitled.clone();
                // The new folder is selected and ready to be named.
                if !self.busy {
                    let out = ops::new_folder(&dir, &name);
                    if let Some(path) = out.created.first() {
                        let visible = path.file_name().unwrap().to_string_lossy().into_owned();
                        self.rename = Some((path.clone(), Field::naming(visible, true)));
                        self.undo.push(out.undo);
                        self.redo.clear();
                        self.load(out.created, cx);
                    } else {
                        self.error = out.errors.first().cloned();
                    }
                }
            }
            Rename => self.rename_start(cx),
            Duplicate => {
                let paths = self.selection();
                let tag = ui().files.copy_tag.clone();
                self.perform(
                    Record::New,
                    move |trash| ops::duplicate(&paths, &tag, trash),
                    cx,
                );
            }
            MoveToTrash => self.trash_paths(self.selection(), cx),
            PutBack => {
                let items: Vec<_> = self
                    .chosen()
                    .iter()
                    .filter_map(|i| i.trashed.clone())
                    .collect();
                self.perform(
                    Record::New,
                    move |trash| ops::apply(Change::Restore(items), trash),
                    cx,
                );
            }
            DeleteNow => {
                self.sheet = Some(if *self.place() == Place::Trash {
                    Sheet::Delete(
                        self.chosen()
                            .iter()
                            .filter_map(|i| i.trashed.clone())
                            .collect(),
                    )
                } else {
                    Sheet::DeletePaths(self.selection())
                });
            }
            EmptyTrash => {
                self.sheet = Some(Sheet::Empty);
                if !self.view.warn_empty {
                    self.confirm(1, cx);
                }
            }
            Copy => self.copy(cx),
            Paste | MovePaste => {
                let paths = Self::clipboard_files(cx);
                if !paths.is_empty() {
                    let dir = self.folder().unwrap().to_owned();
                    self.transfer(paths, dir, command == MovePaste, cx);
                }
            }
            SelectAll => {
                self.selected = self.items.iter().map(|i| i.path.clone()).collect();
                self.selection_changed(cx);
            }
            Undo => self.revert(false, cx),
            Redo => self.revert(true, cx),
            Find => {
                if self.search.is_none() {
                    self.query.scope = self.view.search_scope;
                }
                self.search.get_or_insert_default();
                self.searching = true;
            }
            Back => self.history(false, cx),
            Forward => self.history(true, cx),
            Up => self.up(cx),
            Home => self.go(Place::Folder(self.home.clone()), cx),
            Applications => self.go(Place::Applications, cx),
            Desktop => self.go_user_folder("Desktop", "DESKTOP", cx),
            Documents => self.go_user_folder("Documents", "DOCUMENTS", cx),
            Downloads => self.go_user_folder("Downloads", "DOWNLOAD", cx),
            GoToFolder => self.sheet = Some(Sheet::GoTo(Field::default())),
            ConnectServer => {
                self.sheet = Some(Sheet::Connect(Field::naming("smb://".into(), true)));
            }
            NewWindow => {
                let place = start_place(&self.home);
                cx.defer(move |cx| open_window(place, cx));
            }
            NewTab => {
                self.tabs.push(Tab::new(self.place().clone()));
                self.switch_tab(self.tabs.len() - 1, cx);
            }
            CloseTab => {
                if self.tabs.len() > 1 {
                    self.close_tab(self.tab, cx);
                } else {
                    w.remove_window();
                }
            }
            NextTab => self.switch_tab(self.tab + 1, cx),
            PreviousTab => self.switch_tab(self.tab + self.tabs.len() - 1, cx),
            View(mode) => {
                self.view.mode = mode;
                self.scroll = Default::default();
                self.save_view(cx);
                self.load(self.selection(), cx);
            }
            SortBy(sort) => {
                self.view.reverse = self.view.sort == sort && !self.view.reverse;
                self.view.sort = sort;
                self.save_view(cx);
                self.load(self.selection(), cx);
            }
            ToggleHidden => {
                self.view.hidden = !self.view.hidden;
                self.save_view(cx);
                self.load(self.selection(), cx);
            }
            ToggleStatusBar => {
                self.view.status_bar = !self.view.status_bar;
                self.save_view(cx);
            }
            ToggleSidebar => {
                self.view.sidebar = !self.view.sidebar;
                self.save_view(cx);
            }
            TogglePreview => {
                self.view.preview_pane = !self.view.preview_pane;
                self.save_view(cx);
            }
            ViewOptions => self.options = !self.options,
            GroupBy(group) => {
                self.view.group = group;
                self.save_view(cx);
            }
            Recents => self.go(Place::Recents, cx),
            NewSmartFolder => {
                self.go(Place::Folder(self.home.clone()), cx);
                self.search = Some(Field::default());
                self.query.scope = files::Scope::Home;
                self.searching = true;
            }
            NewFolderWithSelection => {
                let paths = self.selection();
                let dir = self.folder().unwrap().to_owned();
                let name = ui().files.with_items.clone();
                let tag = ui().files.copy_tag.clone();
                self.perform(
                    Record::New,
                    move |trash| {
                        let mut out = ops::new_folder(&dir, &name);
                        if let Some(target) = out.created.first().cloned() {
                            let moved = ops::transfer(
                                &paths,
                                &target,
                                true,
                                |_| Conflict::KeepBoth,
                                &tag,
                                trash,
                                &ops::Progress::default(),
                            );
                            out.undo.extend(moved.undo);
                            out.errors.extend(moved.errors);
                        }
                        out
                    },
                    cx,
                );
            }
            MakeAlias => {
                let paths = self.selection();
                let tag = ui().files.alias_tag.clone();
                self.perform(Record::New, move |_| extra::alias(&paths, &tag), cx);
            }
            Compress => {
                let paths = self.selection();
                let name = ui().files.archive_name.clone();
                self.perform(Record::New, move |_| extra::compress(&paths, &name), cx);
            }
            ShowOriginal => {
                let path = self.chosen().first().map(|i| i.path.clone());
                if let Some(target) = path.and_then(|p| p.canonicalize().ok())
                    && let Some(parent) = target.parent().map(Path::to_owned)
                {
                    self.go(Place::Folder(parent), cx);
                    self.load(vec![target], cx);
                }
            }
            OpenWith => {
                let path = self.selection().remove(0);
                let (target, revision) = (path.clone(), self.revision);
                cx.spawn(async move |view, cx| {
                    let apps = cx
                        .background_executor()
                        .spawn(async move {
                            let handlers = extra::handlers(&target);
                            let mut apps = applications::installed();
                            apps.retain(|a| {
                                a.file
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .is_some_and(|n| handlers.iter().any(|h| h == n))
                            });
                            apps
                        })
                        .await;
                    let _ = view.update(cx, |s, cx| {
                        if revision == s.revision {
                            s.sheet = Some(Sheet::OpenWith {
                                path,
                                apps,
                                always: false,
                            });
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            CopyPath => {
                let text = self
                    .selection()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join("\n");
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            DeselectAll => {
                self.selected.clear();
                self.cursor = None;
                self.peek = None;
            }
            AddToSidebar => {
                let path = self
                    .chosen()
                    .first()
                    .map(|i| i.path.clone())
                    .or_else(|| self.folder().map(Path::to_owned));
                if let Some(path) = path
                    && !self.view.favorites.contains(&path)
                    && !self.folders.contains(&path)
                {
                    self.view.favorites.push(path);
                    self.save_view(cx);
                }
            }
            Eject => {
                let dir = self.folder().unwrap().to_owned();
                let Some(volume) = self.volumes.iter().find(|v| dir.starts_with(v)).cloned() else {
                    return;
                };
                // Leave first, so this window does not keep the volume busy.
                self.go(Place::Folder(self.home.clone()), cx);
                cx.spawn(async move |view, cx| {
                    let ok = cx
                        .background_executor()
                        .spawn(async move {
                            std::process::Command::new("gio")
                                .args(["mount", "-e"])
                                .arg(&volume)
                                .status()
                                .is_ok_and(|s| s.success())
                        })
                        .await;
                    let _ = view.update(cx, |s, cx| {
                        s.volumes = files::volumes();
                        if !ok {
                            s.error = Some(ui().files.failed.clone());
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            Computer => self.go(Place::Folder("/".into()), cx),
            Settings => self.sheet = Some(Sheet::Settings),
            CloseAll => cx.defer(|cx| cx.quit()),
            ShowTabBar => {
                self.view.tab_bar = !self.view.tab_bar;
                self.save_view(cx);
            }
            ToggleToolbar => {
                self.view.toolbar = !self.view.toolbar;
                self.save_view(cx);
            }
            Tag(tag) => {
                let items: Vec<(PathBuf, Vec<extra::Tag>)> = self
                    .chosen()
                    .iter()
                    .map(|i| (i.path.clone(), i.tags.clone()))
                    .collect();
                // One click adds to all, unless all already have it.
                let remove = items.iter().all(|(_, tags)| tags.contains(&tag));
                self.perform(
                    Record::Forget,
                    move |_| {
                        let mut out = Outcome::default();
                        for (path, mut tags) in items {
                            tags.retain(|t| *t != tag);
                            if !remove {
                                tags.push(tag);
                            }
                            if extra::set_tags(&path, &tags) {
                                out.created.push(path);
                            } else {
                                out.errors.push(path.display().to_string());
                            }
                        }
                        out
                    },
                    cx,
                );
            }
            MoveTabToWindow => {
                let place = self.place().clone();
                self.close_tab(self.tab, cx);
                cx.defer(move |cx| open_window(place, cx));
            }
            SaveSearch => {
                let mut query = self.query.clone();
                query.text = self
                    .search
                    .as_ref()
                    .map(|f| f.text.clone())
                    .unwrap_or_default();
                let name = if query.text.is_empty() {
                    ui().files.search.clone()
                } else {
                    query.text.clone()
                };
                let saved = files::Saved {
                    name,
                    root: self.folder().unwrap().to_owned(),
                    query,
                };
                let name = Field::naming(saved.name.clone(), true);
                self.sheet = Some(Sheet::SaveSearch { saved, name });
            }
            TogglePathBar => {
                self.view.path_bar = !self.view.path_bar;
                self.save_view(cx);
            }
        }
        cx.notify();
    }

    fn searching_for_something(&self) -> bool {
        self.search.as_ref().is_some_and(|f| !f.text.is_empty()) || !self.query.filters.is_empty()
    }
    fn open_saved(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(saved) = self.view.saved.get(index).cloned() else {
            return;
        };
        self.go(Place::Folder(saved.root), cx);
        self.search = Some(Field {
            caret: saved.query.text.len(),
            anchor: saved.query.text.len(),
            text: saved.query.text.clone(),
        });
        self.query = saved.query;
        self.load(vec![], cx);
    }
    /// Open or close a folder in place, as its disclosure triangle does.
    fn disclose(&mut self, path: PathBuf, open: bool, cx: &mut Context<Self>) {
        let changed = if open {
            self.expanded.insert(path)
        } else {
            self.expanded.remove(&path)
        };
        if changed {
            self.load(self.selection(), cx);
        }
    }

    fn go_user_folder(&mut self, fallback: &str, key: &str, cx: &mut Context<Self>) {
        let _ = key;
        let path = self
            .folders
            .iter()
            .find(|p| p.file_name().is_some_and(|n| n == fallback))
            .cloned()
            .unwrap_or_else(|| self.home.join(fallback));
        if path.is_dir() {
            self.go(Place::Folder(path), cx);
        }
    }

    fn confirm(&mut self, choice: usize, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.take() else {
            return;
        };
        match sheet {
            Sheet::Conflict {
                sources,
                dir,
                moving,
                mut pending,
                mut chosen,
                all,
            } => {
                let conflict = match choice {
                    2 => Conflict::Replace,
                    3 => Conflict::Skip,
                    4 => Conflict::Merge,
                    _ => Conflict::KeepBoth,
                };
                let answered = if all { pending.len() } else { 1 };
                chosen.extend(pending.drain(..answered).map(|p| (p, conflict)));
                if pending.is_empty() {
                    self.transfer_with(sources, dir, moving, chosen, cx);
                } else {
                    self.sheet = Some(Sheet::Conflict {
                        sources,
                        dir,
                        moving,
                        pending,
                        chosen,
                        all,
                    });
                    cx.notify();
                }
            }
            Sheet::Delete(items) => {
                self.perform(Record::Forget, move |trash| trash.delete(&items), cx)
            }
            Sheet::DeletePaths(paths) => self.perform(
                Record::Forget,
                move |trash| {
                    let moved = ops::apply(Change::Trash(paths), trash);
                    let items: Vec<_> = moved
                        .undo
                        .iter()
                        .flat_map(|c| match c {
                            Change::Restore(items) => items.clone(),
                            _ => vec![],
                        })
                        .collect();
                    let mut out = trash.delete(&items);
                    out.errors.extend(moved.errors);
                    out
                },
                cx,
            ),
            Sheet::Empty => self.perform(Record::Forget, |trash| trash.empty(), cx),
            Sheet::Connect(field) => {
                let address = field.text.trim().to_owned();
                if address.contains("://") {
                    let revision = self.revision;
                    cx.spawn(async move |view, cx| {
                        let found = cx
                            .background_executor()
                            .spawn(async move { extra::connect(&address) })
                            .await;
                        let _ = view.update(cx, |s, cx| match found {
                            Some(path) if revision == s.revision => s.go(Place::Folder(path), cx),
                            Some(_) => {}
                            None => {
                                s.error = Some(ui().files.cannot_connect.clone());
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
            }
            Sheet::GoTo(field) => {
                let text = field.text.trim();
                let path = match text.strip_prefix('~') {
                    Some(rest) => self.home.join(rest.trim_start_matches('/')),
                    None => self.folder().unwrap_or(&self.home).join(text),
                };
                if path.is_dir() {
                    self.go(Place::Folder(path), cx);
                } else {
                    self.error = Some(ui().files.no_folder.clone());
                }
            }
            Sheet::Batch {
                paths,
                names,
                mode,
                fields,
                before,
                style,
                ..
            } => {
                let new = extra::names(&names, &batch(mode, &fields, before, style), &today());
                self.perform(Record::New, move |_| extra::batch_rename(&paths, &new), cx);
            }
            Sheet::SaveSearch { mut saved, name } => {
                if !name.text.trim().is_empty() {
                    saved.name = name.text.trim().to_owned();
                    self.view.saved.retain(|s| s.name != saved.name);
                    self.view.saved.push(saved);
                    self.save_view(cx);
                }
            }
            Sheet::Extension { path, name } => {
                self.perform(Record::New, move |_| ops::rename(&path, &name), cx)
            }
            Sheet::OpenWith { path, apps, always } => {
                if let Some(app) = apps.get(choice) {
                    let desktop = app.file.clone();
                    cx.background_executor()
                        .spawn(async move {
                            if always && let Some(id) = desktop.file_name().and_then(|n| n.to_str())
                            {
                                extra::set_default(&path, id);
                            }
                            let _ = std::process::Command::new("gio")
                                .arg("launch")
                                .arg(desktop)
                                .arg(path)
                                .status();
                        })
                        .detach();
                }
            }
            Sheet::Info {
                item,
                comment,
                saved,
                ..
            } => {
                if comment.text != saved {
                    cx.background_executor()
                        .spawn(async move {
                            extra::set_comment(&item.path, &comment.text);
                        })
                        .detach();
                }
            }
            Sheet::Summary { .. } | Sheet::Settings => {}
        }
        cx.notify();
    }

    fn move_cursor(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        let last = self.items.len() - 1;
        let next = match self.cursor {
            None => {
                if delta > 0 {
                    0
                } else {
                    last
                }
            }
            Some(i) => i.saturating_add_signed(delta).min(last),
        };
        if extend {
            self.extend(next, cx);
        } else {
            self.select_only(next, cx);
        }
    }

    fn type_select(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.typed.1.elapsed().as_millis() > 900 {
            self.typed.0.clear();
        }
        self.typed.0.push_str(&text.to_lowercase());
        self.typed.1 = Instant::now();
        if let Some(i) = self
            .items
            .iter()
            .position(|i| i.name.to_lowercase().starts_with(&self.typed.0))
        {
            self.select_only(i, cx);
        }
    }

    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let m = k.modifiers;
        let key = k.key.as_str();
        // Command-period stops a running copy, as on a Mac.
        if m.platform
            && key == "."
            && let Some(progress) = &self.progress
        {
            progress.stop.store(true, Relaxed);
            return;
        }
        // Editing surfaces take keys first.
        if self.sheet.is_some() {
            match key {
                "escape" => self.sheet = None,
                "enter" => {
                    // Return never picks a destructive answer.
                    if matches!(
                        self.sheet,
                        Some(
                            Sheet::GoTo(_)
                                | Sheet::Connect(_)
                                | Sheet::Info { .. }
                                | Sheet::Summary { .. }
                                | Sheet::Conflict { .. }
                                | Sheet::Batch { .. }
                                | Sheet::SaveSearch { .. }
                                | Sheet::Settings
                        )
                    ) {
                        self.confirm(1, cx);
                    }
                }
                _ => match &mut self.sheet {
                    Some(
                        Sheet::GoTo(field)
                        | Sheet::Connect(field)
                        | Sheet::SaveSearch { name: field, .. }
                        | Sheet::Info { comment: field, .. },
                    ) => {
                        field.key(k, cx);
                    }
                    Some(Sheet::Batch { fields, focus, .. }) => {
                        if key == "tab" {
                            *focus = 1 - *focus;
                        } else {
                            fields[*focus].key(k, cx);
                        }
                    }
                    _ => {}
                },
            }
            cx.notify();
            return;
        }
        if self.rename.is_some() {
            match key {
                "enter" | "tab" => self.rename_commit(cx),
                "escape" => self.rename = None,
                _ => {
                    self.rename.as_mut().unwrap().1.key(k, cx);
                }
            }
            cx.notify();
            return;
        }
        // View and window chords still work while typing a search.
        let window_chord = Command::resolve(k).is_some_and(|c| {
            !matches!(
                c,
                Command::Copy | Command::Paste | Command::SelectAll | Command::Up | Command::Open
            )
        }) && !matches!(key, "left" | "right" | "backspace");
        if self.searching && !matches!(key, "up" | "down") && !window_chord {
            match key {
                "escape" => {
                    self.search = None;
                    self.query = Query::default();
                    self.load(vec![], cx);
                }
                "enter" => self.searching = false,
                _ => {
                    if let Some(field) = &mut self.search {
                        let before = field.text.clone();
                        if field.key(k, cx) && field.text != before {
                            self.load(vec![], cx);
                            self.searching = true;
                        }
                    }
                }
            }
            cx.notify();
            return;
        }
        if let Some(Preview::Pdf(viewer)) = &self.preview
            && viewer.update(cx, |s, cx| s.key(k, cx))
        {
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        if let Some(command) = Command::resolve(k) {
            self.run(command, w, cx);
            return;
        }
        if m.platform || m.control {
            return;
        }
        let step = if self.view.mode == Mode::Icons && self.view.group == Group::None {
            self.columns as isize
        } else {
            1
        };
        match key {
            "escape" => {
                if std::mem::take(&mut self.options) {
                } else if self.menu.take().is_none() && self.preview.take().is_none() {
                    if self.search.take().is_some() {
                        self.query = Query::default();
                        self.load(vec![], cx);
                    } else {
                        self.selected.clear();
                        self.cursor = None;
                        self.peek = None;
                    }
                }
                cx.notify();
            }
            "enter" => self.run(Command::Rename, w, cx),
            "space" => self.run(Command::QuickLook, w, cx),
            "up" => self.move_cursor(-step, m.shift, cx),
            "down" => self.move_cursor(step, m.shift, cx),
            "left" if matches!(self.view.mode, Mode::Icons | Mode::Gallery) => {
                self.move_cursor(-1, m.shift, cx)
            }
            "right" if matches!(self.view.mode, Mode::Icons | Mode::Gallery) => {
                self.move_cursor(1, m.shift, cx)
            }
            "left" | "right" if self.view.mode == Mode::List => {
                if let Some(item) = self.chosen().first().map(|i| (*i).clone()) {
                    if item.folder && (key == "right" || self.expanded.contains(&item.path)) {
                        self.disclose(item.path, key == "right", cx);
                    } else if key == "left"
                        && item.depth > 0
                        && let Some(i) = self
                            .items
                            .iter()
                            .position(|i| Some(i.path.as_path()) == item.path.parent())
                    {
                        self.select_only(i, cx);
                    }
                }
            }
            "left" if self.view.mode == Mode::Columns => {
                if self.folder().is_some_and(|d| d != self.home) {
                    self.up(cx)
                }
            }
            "right" if self.view.mode == Mode::Columns => {
                if let Some(item) = self.chosen().first().filter(|i| i.folder).cloned() {
                    let path = item.path.clone();
                    self.go(Place::Folder(path), cx);
                }
            }
            "tab" => self.move_cursor(if m.shift { -1 } else { 1 }, false, cx),
            "home" => self.scroll.scroll_to_item(0, ScrollStrategy::Top),
            "end" => self
                .scroll
                .scroll_to_item(self.items.len(), ScrollStrategy::Bottom),
            _ => {
                if let Some(text) = &k.key_char {
                    self.type_select(text, cx);
                }
            }
        }
    }
}

fn tree_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(m) if m.is_dir() => tree_size(&entry.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn total_size(path: &Path) -> u64 {
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => tree_size(path),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

fn preview(item: &Item) -> Preview {
    let details = || {
        let size = if item.folder {
            files::size_text(tree_size(&item.path), &ui().decimal_mark)
        } else {
            files::size_text(item.size, &ui().decimal_mark)
        };
        Preview::Details(format!("{}\n{size}\n{}", kind(item), date(item.modified)))
    };
    if item.family() == files::Family::Image && item.size < 40 * 1024 * 1024 {
        return Preview::Image(item.path.clone());
    }
    if item.folder || item.app.is_some() {
        return details();
    }
    if let Some(pages) = extra::pictures(&item.path) {
        return Preview::Pages(pages);
    }
    excerpt(&item.path).map_or_else(details, Preview::Text)
}

/// The first part of a regular UTF-8 file.
fn excerpt(path: &Path) -> Option<String> {
    if !path.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(8192)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(&bytes) {
        Ok(text) => Some(text.to_owned()),
        // The limit may cut the last character in half.
        Err(e) if e.error_len().is_none() => {
            Some(String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned())
        }
        Err(_) => None,
    }
}

fn kind(item: &Item) -> String {
    use files::Family;
    let t = &ui().files;
    if item.link {
        return t.alias.clone();
    }
    let extension = item.extension().to_uppercase();
    let named = |name: &str| {
        if extension.is_empty() {
            name.to_owned()
        } else {
            t.typed.replace("{ext}", &extension).replace("{kind}", name)
        }
    };
    match item.family() {
        Family::Application => t.application.clone(),
        Family::Folder => t.folder.clone(),
        Family::Image => named(&t.image),
        Family::Pdf => named(&t.document),
        Family::Audio => named(&t.audio),
        Family::Video => named(&t.video),
        Family::Archive => named(&t.archive),
        Family::Text => named(&t.text),
        Family::Document => named(&t.document),
    }
}

fn date(time: Option<SystemTime>) -> String {
    let Some(time) = time else {
        return "--".into();
    };
    let time: chrono::DateTime<chrono::Local> = time.into();
    use chrono::Datelike;
    let day = ui()
        .date_format
        .replace("{month}", &ui().short_months[time.month0() as usize])
        .replace("{day}", &time.day().to_string());
    format!("{day} {}, {}", time.year(), time.format(&ui().clock_format))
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

#[::core::prelude::v1::test]
fn one_command_per_chord() {
    let mut seen = HashSet::new();
    for (_, shift, alt, key) in BINDINGS {
        assert!(seen.insert((shift, alt, key)), "duplicate {key}");
    }
    let press = |text| Command::resolve(&Keystroke::parse(text).unwrap());
    assert_eq!(press("super-shift-n"), Some(Command::NewFolder));
    assert_eq!(press("super-alt-v"), Some(Command::MovePaste));
    assert_eq!(press("super-shift->"), Some(Command::ToggleHidden));
    assert_eq!(press("ctrl-c"), None);
}
