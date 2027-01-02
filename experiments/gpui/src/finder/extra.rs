//! Batch rename, aliases, archives, tags and "Open With". System tools do the
//! work so that no new library is needed: `gio` for tags and handlers, `zip`.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use super::ops::{self, Change, Outcome};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Index,
    Counter,
    Date,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Batch {
    Replace {
        find: String,
        with: String,
    },
    Add {
        text: String,
        before: bool,
    },
    Format {
        name: String,
        style: Style,
        before: bool,
        start: u32,
    },
}

fn split(name: &str, folder: bool) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 && !folder => name.split_at(dot),
        _ => (name, ""),
    }
}

/// New names for (name, is a folder) in the order shown.
pub fn names(items: &[(String, bool)], batch: &Batch, date: &str) -> Vec<String> {
    items
        .iter()
        .enumerate()
        .map(|(i, (old, folder))| {
            let (stem, extension) = split(old, *folder);
            match batch {
                Batch::Replace { find, with } if !find.is_empty() => old.replace(find, with),
                Batch::Replace { .. } => old.clone(),
                Batch::Add { text, before: true } => format!("{text}{old}"),
                Batch::Add { text, .. } => format!("{stem}{text}{extension}"),
                Batch::Format {
                    name,
                    style,
                    before,
                    start,
                } => {
                    let n = *start as usize + i;
                    let mark = match style {
                        Style::Index => n.to_string(),
                        Style::Counter => format!("{n:05}"),
                        // The number keeps files taken in the same instant apart.
                        Style::Date if items.len() > 1 => format!("{date} {}", i + 1),
                        Style::Date => date.to_owned(),
                    };
                    if *before {
                        format!("{mark} {name}{extension}")
                    } else {
                        format!("{name} {mark}{extension}")
                    }
                }
            }
        })
        .collect()
}

/// Rename a group at once. Nothing changes unless every new name is usable.
pub fn batch_rename(sources: &[PathBuf], new: &[String]) -> Outcome {
    let mut out = Outcome::default();
    let mut pairs = Vec::new();
    let mut taken = std::collections::HashSet::new();
    for (source, name) in sources.iter().zip(new) {
        let target = source.with_file_name(name);
        let bad = name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']);
        if bad
            || !taken.insert(target.clone())
            || ops::exists(&target) && !sources.contains(&target)
        {
            out.errors.push(format!("{name}: name not available"));
            return out;
        }
        if target != *source {
            pairs.push((source.clone(), target));
        }
    }
    let trash = ops::Trash::new(PathBuf::new(), 0, vec![]);
    ops::apply(Change::Move(pairs), &trash)
}

/// A symbolic link beside each item, as "name alias".
pub fn alias(sources: &[PathBuf], tag: &str) -> Outcome {
    let mut out = Outcome::default();
    for source in sources {
        let (Some(dir), Some(name)) = (source.parent(), source.file_name()) else {
            continue;
        };
        let target = ops::free_name(dir, name, source.is_dir(), tag);
        match std::os::unix::fs::symlink(source, &target) {
            Ok(()) => out.created.push(target),
            Err(e) => out.errors.push(e.to_string()),
        }
    }
    if !out.created.is_empty() {
        out.undo.push(Change::Trash(out.created.clone()));
    }
    out
}

/// "name.zip" for one item, "Archive.zip" for several.
pub fn compress(sources: &[PathBuf], archive: &str) -> Outcome {
    let mut out = Outcome::default();
    let Some(dir) = sources.first().and_then(|p| p.parent()) else {
        return out;
    };
    let mut name = if let [only] = sources {
        only.file_name().unwrap_or_default().to_owned()
    } else {
        archive.into()
    };
    name.push(".zip");
    let target = ops::free_name(dir, &name, false, "");
    let status = Command::new("zip")
        .current_dir(dir)
        .args(["-q", "-r", "-y"])
        .arg(&target)
        .arg("--")
        .args(sources.iter().filter_map(|p| p.file_name()))
        .stdin(Stdio::null())
        .status();
    match status {
        Ok(s) if s.success() => {
            out.undo.push(Change::Trash(vec![target.clone()]));
            out.created.push(target);
        }
        _ => out.errors.push("zip".into()),
    }
    out
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Tag {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Gray,
}

impl Tag {
    pub const ALL: [Tag; 7] = [
        Tag::Red,
        Tag::Orange,
        Tag::Yellow,
        Tag::Green,
        Tag::Blue,
        Tag::Purple,
        Tag::Gray,
    ];
    /// The stored spelling, independent of the interface language.
    pub fn key(self) -> &'static str {
        ["Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Gray"][self as usize]
    }
    pub fn color(self) -> u32 {
        [
            0xff5f57, 0xff9f0a, 0xffd60a, 0x32d74b, 0x0a84ff, 0xbf5af2, 0x98989d,
        ][self as usize]
    }
}

fn parse_tags(listing: &str) -> HashMap<String, Vec<Tag>> {
    listing
        .lines()
        .filter_map(|line| {
            let (name, attributes) = line.split_once('\t')?;
            let value = attributes.split_once("xattr::xdg.tags=")?.1;
            let tags: Vec<Tag> = Tag::ALL
                .into_iter()
                .filter(|t| value.split(',').any(|v| v.trim() == t.key()))
                .collect();
            (!tags.is_empty()).then(|| (name.to_owned(), tags))
        })
        .collect()
}

/// Tags of everything in a folder, with one process for the whole listing.
pub fn tags_in(dir: &Path) -> HashMap<String, Vec<Tag>> {
    Command::new("gio")
        .args(["list", "-h", "-a", "xattr::xdg.tags"])
        .arg(dir)
        .stdin(Stdio::null())
        .output()
        .map(|o| parse_tags(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// Write the whole tag list of one item. An empty list removes it.
pub fn set_tags(path: &Path, tags: &[Tag]) -> bool {
    let mut command = Command::new("gio");
    command.arg("set");
    if tags.is_empty() {
        command.args(["-d"]).arg(path).arg("xattr::xdg.tags");
    } else {
        let value = tags.iter().map(|t| t.key()).collect::<Vec<_>>().join(",");
        command
            .args(["-t", "string"])
            .arg(path)
            .arg("xattr::xdg.tags")
            .arg(value);
    }
    command
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Desktop file IDs of the applications that declare they open this file.
pub fn handlers(path: &Path) -> Vec<String> {
    let run = |args: &[&std::ffi::OsStr]| {
        Command::new("gio")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let info = run(&[
        "info".as_ref(),
        "-a".as_ref(),
        "standard::content-type".as_ref(),
        path.as_os_str(),
    ]);
    let Some(kind) = info
        .lines()
        .find_map(|l| l.trim().strip_prefix("standard::content-type: "))
    else {
        return vec![];
    };
    let mut found: Vec<String> = run(&["mime".as_ref(), kind.as_ref()])
        .lines()
        .map(str::trim)
        .filter_map(|l| l.rsplit(' ').next())
        .filter(|l| l.ends_with(".desktop"))
        .map(str::to_owned)
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Items left in the Trash longer than this many days.
pub fn older_than(trash: &ops::Trash, days: i64) -> Vec<ops::Trashed> {
    let now = chrono::Local::now().naive_local();
    trash
        .list()
        .into_iter()
        .filter(|item| {
            std::fs::read_to_string(&item.info)
                .ok()
                .and_then(|s| {
                    let date = s.lines().find_map(|l| l.strip_prefix("DeletionDate="))?;
                    chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%dT%H:%M:%S").ok()
                })
                .is_some_and(|date| (now - date).num_days() >= days)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[&str]) -> Vec<(String, bool)> {
        names.iter().map(|n| (n.to_string(), false)).collect()
    }

    #[test]
    fn the_three_batch_formats() {
        let two = items(&["IMG 1.jpg", "IMG 2.jpg"]);
        let replace = Batch::Replace {
            find: "IMG".into(),
            with: "Trip".into(),
        };
        assert_eq!(names(&two, &replace, ""), ["Trip 1.jpg", "Trip 2.jpg"]);
        let add = Batch::Add {
            text: " final".into(),
            before: false,
        };
        assert_eq!(names(&two, &add, "")[0], "IMG 1 final.jpg");
        let format = |style, before| Batch::Format {
            name: "Beach".into(),
            style,
            before,
            start: 7,
        };
        assert_eq!(
            names(&two, &format(Style::Index, false), "")[1],
            "Beach 8.jpg"
        );
        assert_eq!(
            names(&two, &format(Style::Counter, true), "")[0],
            "00007 Beach.jpg"
        );
        assert_eq!(
            names(&two, &format(Style::Date, false), "2027-01-01")[1],
            "Beach 2027-01-01 2.jpg"
        );
    }

    #[test]
    fn swaps_are_safe_and_conflicts_change_nothing() {
        let dir = std::env::temp_dir().join(format!("luma-batch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::write(&a, "A").unwrap();
        std::fs::write(&b, "B").unwrap();
        std::fs::write(dir.join("c"), "C").unwrap();
        let sources = [a.clone(), b.clone()];
        assert!(
            !batch_rename(&sources, &["x".into(), "c".into()])
                .errors
                .is_empty()
        );
        assert!(a.exists() && b.exists());
        let swapped = batch_rename(&sources, &["b".into(), "a".into()]);
        assert!(swapped.errors.is_empty(), "{:?}", swapped.errors);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "B");
        let trash = ops::Trash::new(dir.join("Trash"), 0, vec![]);
        ops::apply(swapped.undo[0].clone(), &trash);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "A");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tag_listing() {
        let tags =
            parse_tags("a b\t3\t(regular)\txattr::xdg.tags=Blue,Red,Other\nc\t0\t(regular)\t\n");
        assert_eq!(tags.len(), 1);
        assert_eq!(tags["a b"], [Tag::Red, Tag::Blue]);
    }
}
