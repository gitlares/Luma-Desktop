//! Temporary Finder catalog. Never interpret Exec or start a shell.
use super::*;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

pub struct Entry {
    pub name: String,
    pub icon: Option<PathBuf>,
    pub file: PathBuf,
}

pub fn roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
    {
        roots.push(home.clone());
        roots.push(home.join("flatpak/exports/share"));
    }
    let dirs = std::env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    roots.extend(std::env::split_paths(&dirs).filter(|p| p.is_absolute()));
    roots.extend([
        PathBuf::from("/var/lib/flatpak/exports/share"),
        PathBuf::from("/var/lib/snapd/desktop"),
    ]);
    let mut seen = HashSet::new();
    roots.retain(|p| seen.insert(p.clone()) && p.is_dir());
    roots
}
fn executable(name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let ok = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if name.contains('/') {
        return Path::new(name).is_absolute() && ok(Path::new(name));
    }
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|p| ok(&p.join(name)))
}
fn parse(text: &str, lang: &str) -> Option<(String, String)> {
    let mut lines = text
        .lines()
        .map(str::trim)
        .skip_while(|s| *s != "[Desktop Entry]")
        .skip(1)
        .take_while(|s| !s.starts_with('['))
        .filter_map(|v| v.split_once('='));
    let local = format!("Name[{lang}]");
    let mut is_app = false;
    let mut launch = false;
    let mut name = None;
    let mut translation = None;
    let mut icon = "";
    for (key, value) in &mut lines {
        let v = value.trim();
        match key.trim() {
            "Hidden" | "NoDisplay" if v == "true" => return None,
            "OnlyShowIn" if !v.split(';').any(|k| k == "Luma") => return None,
            "NotShowIn" if v.split(';').any(|k| k == "Luma") => return None,
            "TryExec" if !executable(v) => return None,
            "Type" => is_app = v == "Application",
            "Exec" if !v.is_empty() => launch = true,
            "DBusActivatable" if v == "true" => launch = true,
            "Name" => name = Some(v),
            k if k == local => translation = Some(v),
            "Icon" => icon = v,
            _ => {}
        }
    }
    let label = translation.or(name)?;
    (is_app && launch && !label.is_empty()).then(|| (label.to_owned(), icon.to_owned()))
}
fn files(root: &Path, dir: &Path, output: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = dir.read_dir() else { return };
    for e in entries.flatten() {
        let path = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            files(root, &path, output);
        } else if path.extension().is_some_and(|ext| ext == "desktop") && path.is_file() {
            let id = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('/', "-");
            output.push((id, path));
        }
    }
}
fn scan(roots: &[PathBuf], lang: &str) -> Vec<Entry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for root in roots {
        let mut candidates = vec![];
        let dir = root.join("applications");
        files(&dir, &dir, &mut candidates);
        candidates.sort();
        for (id, file) in candidates {
            if !seen.insert(id) || !file.metadata().is_ok_and(|m| m.len() <= 256 * 1024) {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&file)
                && let Some((name, key)) = parse(&text, lang)
            {
                out.push(Entry {
                    name,
                    icon: dock::resolve_icon(roots, &key),
                    file,
                });
            }
        }
    }
    out.sort_by_cached_key(|a| a.name.to_lowercase());
    out
}
pub fn installed() -> Vec<Entry> {
    scan(&roots(), locale::language())
}
pub fn launch(file: PathBuf) -> bool {
    Command::new("gio")
        .arg("launch")
        .arg(file)
        .stdin(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
#[::core::prelude::v1::test]
fn filters_and_translations() {
    let data =
        "[Desktop Entry]\nType=Application\nExec=example %U\nName=One\nName[es]=Uno\nIcon=test\n";
    assert_eq!(parse(data, "es").unwrap().0, "Uno");
    for field in [
        "Hidden=true",
        "NoDisplay=true",
        "OnlyShowIn=GNOME;",
        "NotShowIn=Luma;",
        "TryExec=/missing-luma-test",
    ] {
        assert!(parse(&format!("{data}{field}"), "en").is_none())
    }
    assert_eq!(
        parse(&format!("{data}[Desktop Action Foo]\nName=Second"), "en")
            .unwrap()
            .0,
        "One"
    );
}
