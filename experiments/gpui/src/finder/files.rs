//! Listing, sorting, sidebar places and view preferences. No UI types here.
use super::{extra, extra::Tag, ops};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub folder: bool,
    pub link: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// Birth time, when the file system records it.
    pub created: Option<SystemTime>,
    /// Indentation of an item shown inside an expanded folder.
    pub depth: u8,
    pub tags: Vec<Tag>,
    /// Set for items inside the Trash.
    pub trashed: Option<ops::Trashed>,
    /// Index into the application catalog for the Applications folder.
    pub app: Option<usize>,
}

impl Item {
    pub fn read(path: PathBuf) -> Option<Self> {
        let name = path.file_name()?.to_string_lossy().into_owned();
        let own = path.symlink_metadata().ok()?;
        let link = own.is_symlink();
        // A link shows what it points at. A broken link stays a file.
        let meta = if link {
            path.metadata().unwrap_or(own)
        } else {
            own
        };
        Some(Self {
            name,
            folder: meta.is_dir(),
            link,
            size: if meta.is_dir() { 0 } else { meta.len() },
            modified: meta.modified().ok(),
            created: meta.created().ok(),
            depth: 0,
            tags: vec![],
            path,
            trashed: None,
            app: None,
        })
    }
    pub fn hidden(&self) -> bool {
        self.name.starts_with('.')
    }
    pub fn extension(&self) -> String {
        self.path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    }
    pub fn family(&self) -> Family {
        if self.app.is_some() {
            return Family::Application;
        }
        if self.folder {
            return Family::Folder;
        }
        match self.extension().as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "tif" | "tiff" => {
                Family::Image
            }
            "pdf" => Family::Pdf,
            "mp3" | "flac" | "ogg" | "wav" | "m4a" | "opus" => Family::Audio,
            "mp4" | "mkv" | "webm" | "mov" | "avi" => Family::Video,
            "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "deb" => Family::Archive,
            "txt" | "md" | "log" | "csv" | "json" | "toml" | "yaml" | "yml" | "xml" | "rs"
            | "py" | "sh" | "c" | "h" | "js" | "ts" | "css" | "html" | "conf" | "ini"
            | "desktop" => Family::Text,
            _ => Family::Document,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Family {
    Application,
    Folder,
    Image,
    Pdf,
    Audio,
    Video,
    Archive,
    Text,
    Document,
}

pub fn list(dir: &Path, hidden: bool) -> io::Result<Vec<Item>> {
    let mut items = Vec::new();
    for entry in fs::read_dir(dir)? {
        let Some(item) = Item::read(entry?.path()) else {
            continue;
        };
        if hidden || !item.hidden() {
            items.push(item);
        }
    }
    tag(&mut items, dir);
    Ok(items)
}

fn tag(items: &mut [Item], dir: &Path) {
    if items.is_empty() {
        return;
    }
    let mut tags = extra::tags_in(dir);
    for item in items {
        if let Some(found) = item.path.file_name().and_then(|n| n.to_str()) {
            item.tags = tags.remove(found).unwrap_or_default();
        }
    }
}

pub fn trash_items(trash: &ops::Trash) -> Vec<Item> {
    trash
        .list()
        .into_iter()
        .filter_map(|record| {
            let mut item = Item::read(record.file.clone())?;
            if let Some(name) = record.original.file_name() {
                item.name = name.to_string_lossy().into_owned();
            }
            item.trashed = Some(record);
            Some(item)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default, Debug)]
pub enum Match {
    #[default]
    Contains,
    Begins,
    Ends,
    Is,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default, Debug)]
pub enum Scope {
    #[default]
    Folder,
    Home,
    Computer,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Age {
    Today,
    Yesterday,
    Week,
    Month,
    Year,
    Older,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum SizeRange {
    Empty,
    Small,
    Medium,
    Large,
    Huge,
}

/// One search criterion. All of them must hold.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Filter {
    Kind(Family),
    Modified(Age),
    Created(Age),
    Size(SizeRange),
    Tag(Tag),
}

#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Query {
    pub text: String,
    pub matching: Match,
    /// Also look inside text files.
    pub contents: bool,
    pub scope: Scope,
    pub filters: Vec<Filter>,
}

pub fn age_of(time: Option<SystemTime>, age: Age) -> bool {
    use chrono::{Datelike, Local};
    let Some(time) = time else { return false };
    let then: chrono::DateTime<Local> = time.into();
    let today = Local::now().date_naive();
    let days = (today - then.date_naive()).num_days();
    match age {
        Age::Today => days <= 0,
        Age::Yesterday => days == 1,
        Age::Week => days < 7,
        Age::Month => days < 30,
        Age::Year => then.year() == today.year(),
        Age::Older => then.year() < today.year(),
    }
}

pub fn size_range(bytes: u64) -> SizeRange {
    match bytes {
        0 => SizeRange::Empty,
        1..1_000_000 => SizeRange::Small,
        1_000_000..100_000_000 => SizeRange::Medium,
        100_000_000..1_000_000_000 => SizeRange::Large,
        _ => SizeRange::Huge,
    }
}

impl Query {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty() && self.filters.is_empty()
    }
    pub fn name_matches(&self, name: &str) -> bool {
        let (name, text) = (name.to_lowercase(), self.text.to_lowercase());
        match self.matching {
            Match::Contains => name.contains(&text),
            Match::Begins => name.starts_with(&text),
            Match::Ends => name.ends_with(&text),
            Match::Is => name == text,
        }
    }
    pub fn accepts(&self, item: &Item) -> bool {
        let filters = self.filters.iter().all(|filter| match *filter {
            Filter::Kind(family) => item.family() == family,
            Filter::Modified(age) => age_of(item.modified, age),
            Filter::Created(age) => age_of(item.created, age),
            Filter::Size(range) => !item.folder && size_range(item.size) == range,
            Filter::Tag(tag) => item.tags.contains(&tag),
        });
        filters
            && (self.name_matches(&item.name)
                || self.contents && !self.text.is_empty() && contains(item, &self.text))
    }
}

/// Whether a small text file holds the words, ignoring case.
fn contains(item: &Item, text: &str) -> bool {
    !item.folder
        && item.size <= 2_000_000
        && matches!(item.family(), Family::Text | Family::Document)
        && item.path.metadata().is_ok_and(|m| m.is_file())
        && fs::read_to_string(&item.path)
            .is_ok_and(|s| s.to_lowercase().contains(&text.to_lowercase()))
}

/// Matching items below a folder, breadth first. Bounded so a huge tree ends.
pub fn search(root: &Path, query: &Query, hidden: bool) -> Vec<Item> {
    const RESULTS: usize = 500;
    const VISITED: usize = 100_000;
    let mut found = Vec::new();
    let mut folders = std::collections::VecDeque::from([root.to_owned()]);
    let mut visited = 0;
    while let Some(dir) = folders.pop_front() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        // Tags need one process per folder, so such a search looks at fewer.
        let tagged = query.filters.iter().any(|f| matches!(f, Filter::Tag(_)));
        let mut tags = if tagged {
            visited += 50;
            extra::tags_in(&dir)
        } else {
            Default::default()
        };
        for entry in entries.flatten() {
            visited += 1;
            if !hidden && entry.file_name().as_encoded_bytes().starts_with(b".") {
                continue;
            }
            // file_type does not follow links, so a loop cannot trap the walk.
            if entry.file_type().is_ok_and(|t| t.is_dir())
                && !["/proc", "/sys", "/dev", "/run"]
                    .iter()
                    .any(|p| entry.path() == Path::new(p))
            {
                folders.push_back(entry.path());
            }
            if let Some(mut item) = Item::read(entry.path()) {
                item.tags = tags.remove(&item.name).unwrap_or_default();
                if query.accepts(&item) {
                    found.push(item);
                }
            }
            if found.len() >= RESULTS || visited >= VISITED {
                return found;
            }
        }
    }
    found
}

/// A search kept in the sidebar, like a Smart Folder.
#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct Saved {
    pub name: String,
    pub root: PathBuf,
    pub query: Query,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default, Debug)]
pub enum Sort {
    #[default]
    Name,
    Modified,
    Size,
    Kind,
    Created,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default, Debug)]
pub enum Group {
    #[default]
    None,
    Name,
    Kind,
    Modified,
    Created,
    Size,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default, Debug)]
pub enum Mode {
    #[default]
    Icons,
    List,
    Columns,
    Gallery,
}

/// The next run of digits without leading zeros.
fn digits(it: &mut std::iter::Peekable<impl Iterator<Item = char>>) -> String {
    let mut run = String::new();
    while let Some(c) = it.next_if(char::is_ascii_digit) {
        run.push(c);
    }
    run.trim_start_matches('0').to_owned()
}

/// Compare digit runs as numbers, so "file 2" comes before "file 10".
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let mut a = a.chars().flat_map(char::to_lowercase).peekable();
    let mut b = b.chars().flat_map(char::to_lowercase).peekable();
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (x, y) = (digits(&mut a), digits(&mut b));
                match x.len().cmp(&y.len()).then_with(|| x.cmp(&y)) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a.next();
                b.next();
            }
        }
    }
}

pub fn sort(items: &mut [Item], by: Sort, reverse: bool) {
    items.sort_by(|a, b| {
        let order = match by {
            Sort::Name => std::cmp::Ordering::Equal,
            // Newest and largest first, like the reference.
            Sort::Modified => b.modified.cmp(&a.modified),
            Sort::Created => b.created.cmp(&a.created),
            Sort::Size => b.size.cmp(&a.size),
            Sort::Kind => (a.family() as u8, a.extension()).cmp(&(b.family() as u8, b.extension())),
        }
        .then_with(|| natural(&a.name, &b.name));
        if reverse { order.reverse() } else { order }
    });
}

pub fn size_text(bytes: u64, mark: &str) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        value /= 1000.;
        unit = next;
        if value < 999.5 {
            break;
        }
    }
    let text = if value < 10. && unit != "KB" {
        format!("{value:.1}")
    } else {
        format!("{value:.0}")
    };
    format!("{} {unit}", text.replace('.', mark))
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum StartAt {
    Home,
    Recents,
    Desktop,
    Documents,
}

/// The settings a folder can keep for itself.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct FolderView {
    pub mode: Mode,
    pub sort: Sort,
    pub reverse: bool,
    pub group: Group,
    pub icon_size: u16,
    pub grid_gap: u16,
    pub text_size: u16,
    pub labels_right: bool,
    pub item_info: bool,
    pub thumbnails: bool,
    pub column_modified: bool,
    pub column_created: bool,
    pub column_size: bool,
    pub column_kind: bool,
}

impl Default for FolderView {
    fn default() -> Self {
        View::default().current()
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct View {
    pub mode: Mode,
    pub sort: Sort,
    pub reverse: bool,
    pub group: Group,
    pub folders_first: bool,
    pub hidden: bool,
    pub path_bar: bool,
    pub status_bar: bool,
    pub sidebar: bool,
    pub preview_pane: bool,
    pub icon_size: u16,
    pub grid_gap: u16,
    pub text_size: u16,
    pub labels_right: bool,
    pub item_info: bool,
    pub thumbnails: bool,
    pub column_modified: bool,
    pub column_created: bool,
    pub column_size: bool,
    pub column_kind: bool,
    pub relative_dates: bool,
    pub folder_sizes: bool,
    pub saved: Vec<Saved>,
    pub show_extensions: bool,
    pub warn_extension: bool,
    pub warn_empty: bool,
    /// Delete items that have been in the Trash for 30 days.
    pub purge_trash: bool,
    pub new_window: StartAt,
    pub search_scope: Scope,
    pub favorites: Vec<PathBuf>,
    pub tab_bar: bool,
    pub toolbar: bool,
    pub tags_in_sidebar: bool,
    /// What folders without settings of their own use.
    pub defaults: Option<FolderView>,
    /// Folders visited lately, newest first.
    pub recent: Vec<PathBuf>,
    /// Folders set to always open their own way.
    pub folders: BTreeMap<String, FolderView>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            mode: Mode::Icons,
            sort: Sort::Name,
            reverse: false,
            group: Group::None,
            folders_first: false,
            hidden: false,
            path_bar: false,
            status_bar: true,
            sidebar: true,
            preview_pane: false,
            icon_size: 64,
            grid_gap: 1,
            text_size: 12,
            labels_right: false,
            item_info: false,
            thumbnails: true,
            column_modified: true,
            column_created: false,
            column_size: true,
            column_kind: true,
            relative_dates: true,
            folder_sizes: false,
            saved: vec![],
            show_extensions: true,
            warn_extension: true,
            warn_empty: true,
            purge_trash: false,
            new_window: StartAt::Home,
            search_scope: Scope::Folder,
            favorites: vec![],
            tab_bar: false,
            toolbar: true,
            tags_in_sidebar: true,
            defaults: None,
            recent: vec![],
            folders: BTreeMap::new(),
        }
    }
}

fn config(home: &Path) -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
}

impl View {
    fn path(home: &Path) -> PathBuf {
        config(home).join("luma/finder.toml")
    }

    pub fn current(&self) -> FolderView {
        FolderView {
            mode: self.mode,
            sort: self.sort,
            reverse: self.reverse,
            group: self.group,
            icon_size: self.icon_size,
            grid_gap: self.grid_gap,
            text_size: self.text_size,
            labels_right: self.labels_right,
            item_info: self.item_info,
            thumbnails: self.thumbnails,
            column_modified: self.column_modified,
            column_created: self.column_created,
            column_size: self.column_size,
            column_kind: self.column_kind,
        }
    }
    fn apply(&mut self, view: FolderView) {
        self.mode = view.mode;
        self.sort = view.sort;
        self.reverse = view.reverse;
        self.group = view.group;
        self.icon_size = view.icon_size;
        self.grid_gap = view.grid_gap;
        self.text_size = view.text_size;
        self.labels_right = view.labels_right;
        self.item_info = view.item_info;
        self.thumbnails = view.thumbnails;
        self.column_modified = view.column_modified;
        self.column_created = view.column_created;
        self.column_size = view.column_size;
        self.column_kind = view.column_kind;
    }
    fn key(folder: &Path) -> String {
        folder.to_string_lossy().into_owned()
    }
    pub fn has_own(&self, folder: &Path) -> bool {
        self.folders.contains_key(&Self::key(folder))
    }
    pub fn set_own(&mut self, folder: &Path, own: bool) {
        if own {
            self.folders.insert(Self::key(folder), self.current());
        } else {
            self.folders.remove(&Self::key(folder));
            self.enter(None);
        }
    }
    /// Show a place the way it was last left.
    pub fn enter(&mut self, folder: Option<&Path>) {
        let own = folder.and_then(|f| self.folders.get(&Self::key(f)));
        if let Some(view) = own.or(self.defaults.as_ref()).copied() {
            self.apply(view);
        }
    }
    /// Keep a change with the folder that has its own view, else as usual.
    pub fn remember(&mut self, folder: Option<&Path>) {
        let current = self.current();
        match folder.and_then(|f| self.folders.get_mut(&Self::key(f))) {
            Some(own) => *own = current,
            None => self.defaults = Some(current),
        }
    }
    pub fn load(home: &Path) -> Self {
        fs::read_to_string(Self::path(home))
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, home: &Path) {
        let path = Self::path(home);
        if let Some(parent) = path.parent()
            && fs::create_dir_all(parent).is_ok()
            && let Ok(text) = toml::to_string(self)
        {
            let _ = fs::write(path, text);
        }
    }
}

/// Folders the person's session defines, in sidebar order.
pub fn user_folders(home: &Path) -> Vec<PathBuf> {
    let text = fs::read_to_string(config(home).join("user-dirs.dirs")).unwrap_or_default();
    [
        ("DESKTOP", "Desktop"),
        ("DOCUMENTS", "Documents"),
        ("DOWNLOAD", "Downloads"),
        ("PICTURES", "Pictures"),
        ("MUSIC", "Music"),
        ("VIDEOS", "Videos"),
    ]
    .into_iter()
    .filter_map(|(key, fallback)| {
        let configured = text.lines().find_map(|line| {
            let value = line
                .trim()
                .strip_prefix(&format!("XDG_{key}_DIR="))?
                .trim_matches('"');
            Some(match value.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None => PathBuf::from(value),
            })
        });
        let path = configured.unwrap_or_else(|| home.join(fallback));
        (path != home && path.is_dir()).then_some(path)
    })
    .collect()
}

/// Removable and additional volumes from the kernel's mount table.
pub fn volumes() -> Vec<PathBuf> {
    let table = fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let mut found: Vec<PathBuf> = table
        .lines()
        .filter_map(|line| line.split(' ').nth(1))
        .map(|p| {
            PathBuf::from(
                p.replace("\\040", " ")
                    .replace("\\011", "\t")
                    .replace("\\134", "\\"),
            )
        })
        .filter(|p| {
            ["/media/", "/run/media/", "/mnt/"]
                .iter()
                .any(|root| p.to_string_lossy().starts_with(root))
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

pub fn trash_for(home: &Path) -> ops::Trash {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    let uid = home.metadata().map(|m| m.uid()).unwrap_or_default();
    ops::Trash::new(data.join("Trash"), uid, volumes())
}

pub fn available(dir: &Path) -> Option<u64> {
    let out = std::process::Command::new("df")
        .args(["-Pk", "--"])
        .arg(dir)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let blocks = text.lines().nth(1)?.split_whitespace().nth(3)?;
    blocks.parse::<u64>().ok().map(|k| k * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_sort_by_value() {
        let mut names = vec!["file 10", "File 2", "a", "file 1"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["a", "file 1", "File 2", "file 10"]);
    }

    #[test]
    fn sizes_use_decimal_units() {
        assert_eq!(size_text(999, "."), "999 B");
        assert_eq!(size_text(1500, "."), "2 KB");
        assert_eq!(size_text(2_500_000, ","), "2,5 MB");
        assert_eq!(size_text(24_000_000_000, "."), "24 GB");
    }

    #[test]
    fn hidden_files_and_search() {
        let dir = std::env::temp_dir().join(format!("luma-files-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join(".secret"), "").unwrap();
        fs::write(dir.join("sub/Report.txt"), "").unwrap();
        assert_eq!(list(&dir, false).unwrap().len(), 1);
        assert_eq!(list(&dir, true).unwrap().len(), 2);
        let mut query = Query {
            text: "report".into(),
            ..Default::default()
        };
        assert_eq!(search(&dir, &query, false)[0].name, "Report.txt");
        query.filters = vec![Filter::Kind(Family::Image)];
        assert!(search(&dir, &query, false).is_empty());
        query.filters = vec![Filter::Kind(Family::Text), Filter::Modified(Age::Today)];
        assert_eq!(search(&dir, &query, false).len(), 1);
        query.matching = Match::Ends;
        assert!(search(&dir, &query, false).is_empty());
        fs::write(dir.join("sub/other.md"), "Quarterly REPORT").unwrap();
        (query.matching, query.contents) = (Match::Contains, true);
        assert_eq!(search(&dir, &query, false).len(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_keeps_its_own_view() {
        let (a, b) = (Path::new("/a"), Path::new("/b"));
        let mut view = View::default();
        view.enter(Some(a));
        view.set_own(a, true);
        view.mode = Mode::List;
        view.remember(Some(a));
        view.enter(Some(b));
        assert_eq!(view.mode, Mode::List, "nothing was saved as usual yet");
        view.mode = Mode::Icons;
        view.remember(Some(b));
        view.enter(Some(a));
        assert_eq!(view.mode, Mode::List);
        let text = toml::to_string(&view).unwrap();
        let mut read: View = toml::from_str(&text).unwrap();
        read.enter(Some(b));
        assert_eq!(read.mode, Mode::Icons);
    }
}
