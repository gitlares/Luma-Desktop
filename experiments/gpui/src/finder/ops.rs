//! File operations. Nothing here overwrites: a taken name gets a new one, and
//! replacing first moves the old item to the Trash so it can be undone.
//! The Trash follows the freedesktop.org Trash specification 1.0.
use std::{
    ffi::{OsStr, OsString},
    fs, io,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
};

/// A step that can be applied now. Applying it yields the step that reverts it.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Move(Vec<(PathBuf, PathBuf)>),
    Trash(Vec<PathBuf>),
    Restore(Vec<Trashed>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trashed {
    pub file: PathBuf,
    pub info: PathBuf,
    pub original: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Conflict {
    KeepBoth,
    Replace,
    Skip,
    /// Only for two folders. Same-named files inside are replaced.
    Merge,
}

/// Shared with the window while a copy or move runs.
#[derive(Default, Debug)]
pub struct Progress {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub stop: AtomicBool,
}

#[derive(Default, Debug)]
pub struct Outcome {
    /// What reverts the work that succeeded, newest last.
    pub undo: Vec<Change>,
    /// Items that now exist because of this operation.
    pub created: Vec<PathBuf>,
    pub errors: Vec<String>,
}

impl Outcome {
    fn fail(&mut self, path: &Path, error: io::Error) {
        let name = path.file_name().unwrap_or(path.as_os_str());
        self.errors
            .push(format!("{}: {error}", name.to_string_lossy()));
    }
}

pub fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn stem_and_extension(name: &OsStr, folder: bool) -> (OsString, OsString) {
    let bytes = name.as_bytes();
    match bytes.iter().rposition(|&b| b == b'.') {
        Some(dot) if dot > 0 && !folder => (
            OsString::from_vec(bytes[..dot].to_vec()),
            OsString::from_vec(bytes[dot..].to_vec()),
        ),
        _ => (name.to_owned(), OsString::new()),
    }
}

/// "name", then "name 2", "name 3". With a tag: "name copy", "name copy 2".
pub fn free_name(dir: &Path, name: &OsStr, folder: bool, tag: &str) -> PathBuf {
    let (stem, extension) = stem_and_extension(name, folder);
    let mut n = 1;
    loop {
        let mut candidate = stem.clone();
        if !tag.is_empty() {
            candidate.push(format!(" {tag}"));
        }
        if n > 1 {
            candidate.push(format!(" {n}"));
        }
        candidate.push(&extension);
        let path = dir.join(candidate);
        if !exists(&path) {
            return path;
        }
        n += 1;
    }
}

/// Copy a file, link or tree to a path that does not exist yet.
fn copy_new(from: &Path, to: &Path, progress: &Progress) -> io::Result<()> {
    if progress.stop.load(Relaxed) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let meta = from.symlink_metadata()?;
    if meta.is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from)?, to)
    } else if meta.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_new(&entry.path(), &to.join(entry.file_name()), progress)?;
        }
        // Set last, so a read-only folder can still receive its contents.
        fs::set_permissions(to, meta.permissions())
    } else if meta.is_file() {
        let mut source = fs::File::open(from)?;
        let mut target = fs::File::create_new(to)?;
        // A bounded `io::copy` keeps the kernel's fast path and stays cancellable.
        loop {
            let copied = io::copy(&mut io::Read::take(&mut source, 8 << 20), &mut target)?;
            progress.done.fetch_add(copied, Relaxed);
            if copied == 0 {
                break;
            }
            if progress.stop.load(Relaxed) {
                return Err(io::ErrorKind::Interrupted.into());
            }
        }
        target.set_permissions(meta.permissions())?;
        if let Ok(time) = meta.modified() {
            target.set_modified(time)?;
        }
        Ok(())
    } else {
        Err(io::ErrorKind::Unsupported.into())
    }
}

fn remove(path: &Path) -> io::Result<()> {
    if path.symlink_metadata()?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn copy_or_clean(from: &Path, to: &Path, progress: &Progress) -> io::Result<()> {
    if exists(to) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    copy_new(from, to, progress).inspect_err(|_| {
        // Only the partial copy made here is removed.
        let _ = remove(to);
    })
}

/// Rename, or copy and then delete when the target is on another volume.
fn relocate(from: &Path, to: &Path) -> io::Result<()> {
    relocate_reporting(from, to, &Progress::default())
}

fn relocate_reporting(from: &Path, to: &Path, progress: &Progress) -> io::Result<()> {
    if exists(to) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    match fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_or_clean(from, to, progress)?;
            remove(from)
        }
        other => other,
    }
}

fn inside(path: &Path, parent: &Path) -> bool {
    match (path.canonicalize(), parent.canonicalize()) {
        (Ok(path), Ok(parent)) => path.starts_with(parent),
        _ => false,
    }
}

/// Names that already exist in the destination and would need a decision.
pub fn conflicts(sources: &[PathBuf], dir: &Path) -> Vec<PathBuf> {
    sources
        .iter()
        .filter(|s| s.parent() != Some(dir))
        .filter(|s| s.file_name().is_some_and(|n| exists(&dir.join(n))))
        .cloned()
        .collect()
}

/// Bytes in the files of a tree, not following links.
fn bytes(path: &Path) -> u64 {
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| bytes(&e.path()))
            .sum(),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }
}

fn real_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

struct Job<'a> {
    moving: bool,
    trash: &'a Trash,
    progress: &'a Progress,
    out: Outcome,
    moved: Vec<(PathBuf, PathBuf)>,
    copied: Vec<PathBuf>,
}

impl Job<'_> {
    fn stopped(&self) -> bool {
        self.progress.stop.load(Relaxed)
    }

    fn bring(&mut self, source: &Path, target: PathBuf) {
        let result = if self.moving {
            relocate_reporting(source, &target, self.progress)
        } else {
            copy_or_clean(source, &target, self.progress)
        };
        match result {
            Ok(()) => {
                if self.moving {
                    self.moved.push((target.clone(), source.to_owned()));
                } else {
                    self.copied.push(target.clone());
                }
                self.out.created.push(target);
            }
            // Cancelling is the person's choice, not a failure to report.
            Err(_) if self.stopped() => {}
            Err(e) => self.out.fail(source, e),
        }
    }

    /// Move an item that is in the way to the Trash, so undo can bring it back.
    fn set_aside(&mut self, target: &Path) -> bool {
        match self.trash.put(target) {
            Ok(old) => {
                self.out.undo.push(Change::Restore(vec![old]));
                true
            }
            Err(e) => {
                self.out.fail(target, e);
                false
            }
        }
    }

    fn record(&mut self) {
        if !self.moved.is_empty() {
            let moved = std::mem::take(&mut self.moved);
            self.out.undo.push(Change::Move(moved));
        }
        if !self.copied.is_empty() {
            let copied = std::mem::take(&mut self.copied);
            self.out.undo.push(Change::Trash(copied));
        }
    }

    fn merge(&mut self, source: &Path, target: &Path) {
        let entries = match fs::read_dir(source) {
            Ok(entries) => entries.flatten().collect::<Vec<_>>(),
            Err(e) => return self.out.fail(source, e),
        };
        for entry in entries {
            if self.stopped() {
                return;
            }
            let (child, into) = (entry.path(), target.join(entry.file_name()));
            if !exists(&into) {
                self.bring(&child, into);
            } else if real_folder(&child) && real_folder(&into) {
                self.merge(&child, &into);
            } else if self.set_aside(&into) {
                self.bring(&child, into);
            }
        }
        // A moved folder that gave everything away goes to the Trash. Recorded
        // last, so undo brings the folder back before its contents.
        if self.moving && fs::read_dir(source).is_ok_and(|mut d| d.next().is_none()) {
            self.record();
            self.set_aside(source);
        }
    }
}

/// Copy or move items into a folder. `choose` answers for each taken name.
pub fn transfer(
    sources: &[PathBuf],
    dir: &Path,
    moving: bool,
    choose: impl Fn(&Path) -> Conflict,
    copy_tag: &str,
    trash: &Trash,
    progress: &Progress,
) -> Outcome {
    let mut job = Job {
        moving,
        trash,
        progress,
        out: Outcome::default(),
        moved: Vec::new(),
        copied: Vec::new(),
    };
    // A move within a volume is a rename and copies no bytes.
    let device = |p: &Path| p.symlink_metadata().map(|m| m.dev()).ok();
    let total = sources
        .iter()
        .filter(|s| !moving || device(s) != device(dir))
        .map(|s| bytes(s))
        .sum();
    progress.total.store(total, Relaxed);
    for source in sources {
        if job.stopped() {
            break;
        }
        let Some(name) = source.file_name() else {
            continue;
        };
        let same = source.parent() == Some(dir);
        if moving && same {
            continue;
        }
        let folder = real_folder(source);
        if folder && inside(dir, source) {
            job.out.fail(source, io::ErrorKind::InvalidInput.into());
            continue;
        }
        let mut target = dir.join(name);
        if same {
            target = free_name(dir, name, folder, copy_tag);
        } else if exists(&target) {
            match choose(source) {
                Conflict::Skip => continue,
                Conflict::KeepBoth => target = free_name(dir, name, folder, ""),
                // Never trash or merge something that holds the item being moved.
                Conflict::Replace | Conflict::Merge if inside(source, &target) => {
                    job.out.fail(source, io::ErrorKind::InvalidInput.into());
                    continue;
                }
                Conflict::Merge if folder && real_folder(&target) => {
                    job.merge(source, &target);
                    continue;
                }
                // Merging needs two folders. Keep both otherwise.
                Conflict::Merge => target = free_name(dir, name, folder, ""),
                Conflict::Replace => {
                    if !job.set_aside(&target) {
                        continue;
                    }
                }
            }
        }
        job.bring(source, target);
    }
    job.record();
    job.out
}

pub fn duplicate(sources: &[PathBuf], copy_tag: &str, trash: &Trash) -> Outcome {
    let mut out = Outcome::default();
    for source in sources {
        let Some(dir) = source.parent() else { continue };
        let one = transfer(
            std::slice::from_ref(source),
            dir,
            false,
            |_| Conflict::KeepBoth,
            copy_tag,
            trash,
            &Progress::default(),
        );
        out.created.extend(one.created);
        out.errors.extend(one.errors);
    }
    if !out.created.is_empty() {
        out.undo.push(Change::Trash(out.created.clone()));
    }
    out
}

pub fn new_folder(dir: &Path, name: &str) -> Outcome {
    let mut out = Outcome::default();
    let path = free_name(dir, OsStr::new(name), true, "");
    match fs::create_dir(&path) {
        Ok(()) => {
            out.undo.push(Change::Trash(vec![path.clone()]));
            out.created.push(path);
        }
        Err(e) => out.fail(&path, e),
    }
    out
}

pub fn rename(path: &Path, name: &str) -> Outcome {
    let mut out = Outcome::default();
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        out.fail(path, io::ErrorKind::InvalidInput.into());
        return out;
    }
    let target = path.with_file_name(name);
    if target == path {
        return out;
    }
    match relocate(path, &target) {
        Ok(()) => {
            out.undo
                .push(Change::Move(vec![(target.clone(), path.to_owned())]));
            out.created.push(target);
        }
        Err(e) => out.fail(path, e),
    }
    out
}

/// Apply one step and report what reverts it.
pub fn apply(change: Change, trash: &Trash) -> Outcome {
    let mut out = Outcome::default();
    match change {
        Change::Move(mut pairs) => {
            let mut back = Vec::new();
            // When a new name is another item's old name, step aside first.
            if pairs
                .iter()
                .any(|(_, to)| pairs.iter().any(|(from, _)| from == to))
            {
                for (n, (from, _)) in pairs.iter_mut().enumerate() {
                    let aside =
                        from.with_file_name(format!(".luma-rename-{}-{n}", std::process::id()));
                    match relocate(from, &aside) {
                        Ok(()) => {
                            // The reverse step must name the original.
                            let original = std::mem::replace(from, aside);
                            back.push((original, PathBuf::new()));
                        }
                        Err(e) => out.fail(from, e),
                    }
                }
            }
            let originals: Vec<PathBuf> = back.drain(..).map(|(from, _)| from).collect();
            for (n, (from, to)) in pairs.into_iter().enumerate().rev() {
                match relocate(&from, &to) {
                    Ok(()) => {
                        out.created.push(to.clone());
                        let was = originals.get(n).cloned().unwrap_or(from);
                        back.push((to, was));
                    }
                    Err(e) => out.fail(&from, e),
                }
            }
            if !back.is_empty() {
                out.undo.push(Change::Move(back));
            }
        }
        Change::Trash(paths) => {
            let mut back = Vec::new();
            for path in paths {
                match trash.put(&path) {
                    Ok(item) => back.push(item),
                    Err(e) => out.fail(&path, e),
                }
            }
            if !back.is_empty() {
                out.undo.push(Change::Restore(back));
            }
        }
        Change::Restore(items) => {
            let mut back = Vec::new();
            for item in items {
                match trash.restore(&item) {
                    Ok(()) => {
                        out.created.push(item.original.clone());
                        back.push(item.original);
                    }
                    Err(e) => out.fail(&item.original, e),
                }
            }
            if !back.is_empty() {
                out.undo.push(Change::Trash(back));
            }
        }
    }
    out
}

fn encode(path: &Path) -> String {
    let mut out = String::new();
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode(text: &str) -> PathBuf {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = text.get(i + 1..i + 3)
            && let Ok(b) = u8::from_str_radix(hex, 16)
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    PathBuf::from(OsString::from_vec(out))
}

/// The home trash and the per-volume trashes of the same user.
#[derive(Clone)]
pub struct Trash {
    home: PathBuf,
    uid: u32,
    volumes: Vec<PathBuf>,
}

impl Trash {
    pub fn new(home: PathBuf, uid: u32, volumes: Vec<PathBuf>) -> Self {
        Self { home, uid, volumes }
    }

    /// The Trash of the home volume.
    pub fn folder(&self) -> &Path {
        &self.home
    }

    fn device(path: &Path) -> Option<u64> {
        path.ancestors()
            .find_map(|p| p.symlink_metadata().ok().map(|m| m.dev()))
    }

    /// The trash that can receive a file with a rename, and the root that
    /// relative paths in its records refer to.
    fn folder_for(&self, path: &Path) -> (PathBuf, Option<PathBuf>) {
        let parent = path.parent().unwrap_or(path);
        let device = Self::device(parent);
        if device == Self::device(&self.home) {
            return (self.home.clone(), None);
        }
        let top = parent
            .ancestors()
            .take_while(|p| Self::device(p) == device)
            .last()
            .unwrap_or(parent);
        (
            top.join(format!(".Trash-{}", self.uid)),
            Some(top.to_owned()),
        )
    }

    pub fn put(&self, path: &Path) -> io::Result<Trashed> {
        use std::io::Write;
        let (trash, top) = self.folder_for(path);
        let (files, info) = (trash.join("files"), trash.join("info"));
        fs::create_dir_all(&files)?;
        fs::create_dir_all(&info)?;
        let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let (stem, extension) = stem_and_extension(name, path.is_dir());
        let stored = top
            .as_ref()
            .and_then(|top| path.strip_prefix(top).ok())
            .unwrap_or(path);
        let record = format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            encode(stored),
            chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")
        );
        // Creating the record first reserves the name, as the specification asks.
        for n in 1.. {
            let mut candidate = stem.clone();
            if n > 1 {
                candidate.push(format!(" {n}"));
            }
            candidate.push(&extension);
            let mut record_name = candidate.clone();
            record_name.push(".trashinfo");
            let record_path = info.join(record_name);
            let target = files.join(&candidate);
            if exists(&target) {
                continue;
            }
            match fs::File::create_new(&record_path) {
                Ok(mut file) => {
                    let result = file
                        .write_all(record.as_bytes())
                        .and_then(|()| relocate(path, &target));
                    return match result {
                        Ok(()) => Ok(Trashed {
                            file: target,
                            info: record_path,
                            original: path.to_owned(),
                        }),
                        Err(e) => {
                            let _ = fs::remove_file(record_path);
                            Err(e)
                        }
                    };
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }

    pub fn restore(&self, item: &Trashed) -> io::Result<()> {
        if let Some(parent) = item.original.parent() {
            fs::create_dir_all(parent)?;
        }
        relocate(&item.file, &item.original)?;
        let _ = fs::remove_file(&item.info);
        Ok(())
    }

    fn folders(&self) -> Vec<(PathBuf, Option<PathBuf>)> {
        let mut folders = vec![(self.home.clone(), None)];
        for volume in &self.volumes {
            folders.push((
                volume.join(format!(".Trash-{}", self.uid)),
                Some(volume.clone()),
            ));
        }
        folders
    }

    pub fn list(&self) -> Vec<Trashed> {
        let mut items = Vec::new();
        for (trash, top) in self.folders() {
            let Ok(entries) = fs::read_dir(trash.join("files")) else {
                continue;
            };
            for entry in entries.flatten() {
                let mut name = entry.file_name();
                name.push(".trashinfo");
                let info = trash.join("info").join(name);
                let original = fs::read_to_string(&info)
                    .ok()
                    .and_then(|s| s.lines().find_map(|l| l.strip_prefix("Path=")).map(decode))
                    .map(|p| match &top {
                        Some(top) if p.is_relative() => top.join(p),
                        _ => p,
                    });
                if let Some(original) = original {
                    items.push(Trashed {
                        file: entry.path(),
                        info,
                        original,
                    });
                }
            }
        }
        items
    }

    /// Permanent. The caller confirms with the person first.
    pub fn delete(&self, items: &[Trashed]) -> Outcome {
        let mut out = Outcome::default();
        for item in items {
            match remove(&item.file) {
                Ok(()) => {
                    let _ = fs::remove_file(&item.info);
                }
                Err(e) => out.fail(&item.file, e),
            }
        }
        out
    }

    pub fn empty(&self) -> Outcome {
        let out = self.delete(&self.list());
        // Files left without a record belong to nobody else.
        for (trash, _) in self.folders() {
            if let Ok(entries) = fs::read_dir(trash.join("files")) {
                for entry in entries.flatten() {
                    let _ = remove(&entry.path());
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lab(name: &str) -> (PathBuf, Trash) {
        let dir = std::env::temp_dir().join(format!("luma-ops-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::create_dir_all(dir.join("b")).unwrap();
        let uid = dir.metadata().unwrap().uid();
        let trash = Trash::new(dir.join("Trash"), uid, vec![]);
        (dir, trash)
    }
    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn names_never_collide() {
        let (dir, trash) = lab("names");
        let file = dir.join("a/one.txt");
        fs::write(&file, "1").unwrap();
        let sources = std::slice::from_ref(&file);
        let first = duplicate(sources, "copy", &trash);
        let second = duplicate(sources, "copy", &trash);
        assert_eq!(first.created, [dir.join("a/one copy.txt")]);
        assert_eq!(second.created, [dir.join("a/one copy 2.txt")]);
        assert_eq!(new_folder(&dir, "a").created, [dir.join("a 2")]);
        assert!(!rename(&file, "one copy.txt").errors.is_empty());
        assert!(!rename(&file, "../out").errors.is_empty());
        assert_eq!(read(file), "1");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn replace_is_reversible() {
        let (dir, trash) = lab("replace");
        fs::write(dir.join("a/f"), "new").unwrap();
        fs::write(dir.join("b/f"), "old").unwrap();
        let source = vec![dir.join("a/f")];
        assert_eq!(conflicts(&source, &dir.join("b")), source);
        let done = transfer(
            &source,
            &dir.join("b"),
            true,
            |_| Conflict::Replace,
            "copy",
            &trash,
            &Progress::default(),
        );
        assert!(done.errors.is_empty(), "{:?}", done.errors);
        assert_eq!(read(dir.join("b/f")), "new");
        for change in done.undo.into_iter().rev() {
            assert!(apply(change, &trash).errors.is_empty());
        }
        assert_eq!(read(dir.join("a/f")), "new");
        assert_eq!(read(dir.join("b/f")), "old");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_cannot_enter_itself() {
        let (dir, trash) = lab("itself");
        fs::create_dir_all(dir.join("a/x/y")).unwrap();
        let out = transfer(
            &[dir.join("a/x")],
            &dir.join("a/x/y"),
            false,
            |_| Conflict::KeepBoth,
            "copy",
            &trash,
            &Progress::default(),
        );
        assert_eq!(out.errors.len(), 1);
        assert!(out.created.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn trash_records_restore_and_redo() {
        let (dir, trash) = lab("trash");
        let file = dir.join("a/año 100%.txt");
        fs::write(&file, "x").unwrap();
        let gone = apply(Change::Trash(vec![file.clone()]), &trash);
        assert!(!exists(&file));
        let listed = trash.list();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].original, file);
        assert!(read(listed[0].info.clone()).contains("a%C3%B1o%20100%25.txt"));
        let back = apply(gone.undo[0].clone(), &trash);
        assert_eq!(read(file.clone()), "x");
        assert!(trash.list().is_empty());
        apply(back.undo[0].clone(), &trash);
        assert!(!exists(&file));
        assert!(trash.empty().errors.is_empty());
        assert!(trash.list().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn links_are_copied_as_links() {
        let (dir, trash) = lab("links");
        std::os::unix::fs::symlink("/nowhere", dir.join("a/link")).unwrap();
        let out = transfer(
            &[dir.join("a/link")],
            &dir.join("b"),
            false,
            |_| Conflict::KeepBoth,
            "copy",
            &trash,
            &Progress::default(),
        );
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert_eq!(
            fs::read_link(dir.join("b/link")).unwrap(),
            Path::new("/nowhere")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn merging_replaces_inside_and_undoes() {
        let (dir, trash) = lab("merge");
        for (path, text) in [
            ("a/d/new", "1"),
            ("a/d/same", "2"),
            ("b/d/same", "3"),
            ("b/d/kept", "4"),
        ] {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let done = transfer(
            &[dir.join("a/d")],
            &dir.join("b"),
            true,
            |_| Conflict::Merge,
            "copy",
            &trash,
            &Progress::default(),
        );
        assert!(done.errors.is_empty(), "{:?}", done.errors);
        assert_eq!(read(dir.join("b/d/same")), "2");
        assert_eq!(read(dir.join("b/d/new")), "1");
        assert_eq!(read(dir.join("b/d/kept")), "4");
        assert!(!exists(&dir.join("a/d")));
        for change in done.undo.into_iter().rev() {
            let out = apply(change, &trash);
            assert!(out.errors.is_empty(), "{:?}", out.errors);
        }
        assert_eq!(read(dir.join("a/d/same")), "2");
        assert_eq!(read(dir.join("a/d/new")), "1");
        assert_eq!(read(dir.join("b/d/same")), "3");
        assert!(!exists(&dir.join("b/d/new")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skipping_and_stopping_leave_files_alone() {
        let (dir, trash) = lab("stop");
        fs::write(dir.join("a/f"), "new").unwrap();
        fs::write(dir.join("b/f"), "old").unwrap();
        let progress = Progress::default();
        let run = |progress: &Progress| {
            transfer(
                &[dir.join("a/f")],
                &dir.join("b"),
                false,
                |_| Conflict::Skip,
                "copy",
                &trash,
                progress,
            )
        };
        assert!(run(&progress).created.is_empty());
        progress.stop.store(true, Relaxed);
        fs::remove_file(dir.join("b/f")).unwrap();
        let out = run(&progress);
        assert!(out.created.is_empty() && out.errors.is_empty());
        assert!(!exists(&dir.join("b/f")));
        assert_eq!(progress.total.load(Relaxed), 3);
        fs::remove_dir_all(dir).unwrap();
    }
}
