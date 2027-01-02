//! Shared XDG application catalog. Never interpret Exec or start a shell.
use super::*;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Entry {
    pub id: String,
    class: String,
    pub name: String,
    pub icon: Option<PathBuf>,
    pub file: PathBuf,
    pub category: usize,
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
pub(super) fn executable(name: &str) -> bool {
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
// Zero represents uncategorized entries, which remain visible under All.
pub const GROUPS: usize = 8;
fn classify(values: &str) -> usize {
    values
        .split(';')
        .find_map(|v| {
            Some(match v.trim() {
                "Development" | "IDE" => 1,
                "Network" | "Chat" | "Email" => 2,
                "Office" | "Finance" => 3,
                "Utility" | "System" | "Settings" => 4,
                "AudioVideo" | "Audio" | "Video" => 5,
                "Game" => 6,
                "Graphics" | "Photography" => 7,
                "Education" | "Science" | "Reference" => 8,
                _ => return None,
            })
        })
        .unwrap_or(0)
}
impl Entry {
    pub fn face(&self, n: f32) -> Div {
        if let Some(path) = &self.icon {
            div()
                .size(px(n))
                .child(img(path.clone()).size_full().object_fit(ObjectFit::Contain))
        } else {
            dock::icon_for('A', n)
        }
    }
}
#[::core::prelude::v1::test]
fn main_category_ignores_unknown_keys() {
    assert_eq!(classify("X-Vendor;Development;Utility;"), 1);
    assert_eq!(classify("Unknown;"), 0);
    assert_eq!(classify("System;"), 4);
}
fn parse(text: &str, lang: &str) -> Option<(String, String, usize)> {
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
    let mut category = 0;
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
            "Categories" => category = classify(v),
            _ => {}
        }
    }
    let label = translation.or(name)?;
    (is_app && launch && !label.is_empty()).then(|| (label.to_owned(), icon.to_owned(), category))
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
            if !seen.insert(id.clone()) || !file.metadata().is_ok_and(|m| m.len() <= 256 * 1024) {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&file)
                && let Some((name, key, category)) = parse(&text, lang)
            {
                let class = text
                    .lines()
                    .skip_while(|s| s.trim() != "[Desktop Entry]")
                    .skip(1)
                    .take_while(|s| !s.trim().starts_with('['))
                    .find_map(|s| s.trim().strip_prefix("StartupWMClass="))
                    .unwrap_or("")
                    .to_owned();
                out.push(Entry {
                    id: id.trim_end_matches(".desktop").to_owned(),
                    class,
                    name,
                    category,
                    icon: dock::resolve_icon(roots, &key),
                    file,
                });
            }
        }
    }
    // Keep both launchers and preserve localized and user-defined names.
    if let Some(native) = out.iter().find(|a| a.id == "org.luma.Terminal")
        && let Some(other) = out
            .iter()
            .position(|a| a.id == "org.gnome.Ptyxis" && a.name == native.name)
    {
        out[other].name.push_str(" (Ptyxis)");
    }
    out.sort_by_cached_key(|a| a.name.to_lowercase());
    out
}
pub fn resolve<'a>(entries: &'a [Entry], id: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| e.id == id).or_else(|| {
        let mut possible = entries.iter().filter(|e| {
            e.class.eq_ignore_ascii_case(id)
                || e.id.eq_ignore_ascii_case(id)
                || e.id.eq_ignore_ascii_case(&format!("{id}_{id}"))
        });
        let first = possible.next()?;
        possible.next().is_none().then_some(first)
    })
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

#[::core::prelude::v1::test]
fn user_entries_override_system_ids_without_running_commands() {
    use std::os::unix::fs::symlink;
    let root = std::env::temp_dir().join(format!("luma-catalog-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let user = root.join("user");
    let system = root.join("system");
    let home = user.join("applications");
    let global = system.join("applications");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(global.join("tools")).unwrap();
    let marker = root.join("unexpected-launch");
    let command = format!(
        "[Desktop Entry]\nType=Application\nExec=touch {}\n",
        marker.display()
    );
    fs::write(
        global.join("tools/paint.desktop"),
        format!("{command}Name=Paint"),
    )
    .unwrap();
    fs::write(
        home.join("tools-paint.desktop"),
        "[Desktop Entry]\nHidden=true",
    )
    .unwrap();
    fs::write(
        global.join("files.desktop"),
        format!("{command}Name=System Files"),
    )
    .unwrap();
    fs::write(
        home.join("files.desktop"),
        format!("{command}Name=Files\nName[es]=Archivos\nIcon=unknown"),
    )
    .unwrap();
    fs::write(
        global.join("clock.desktop"),
        "[Desktop Entry]\nType=Application\nDBusActivatable=true\nOnlyShowIn=Luma;\nName=Clock",
    )
    .unwrap();
    symlink(&global, global.join("tools/loop")).unwrap();
    let apps = scan(&[user, system], "es");
    assert_eq!(
        apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["Archivos", "Clock"]
    );
    assert_eq!(apps[0].file, home.join("files.desktop"));
    assert!(apps[0].icon.is_none());
    assert!(!marker.exists());
    fs::remove_dir_all(root).unwrap();
}

#[::core::prelude::v1::test]
fn terminal_collision_keeps_both_launchers() {
    let root = std::env::temp_dir().join(format!("luma-terminals-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = root.join("applications");
    fs::create_dir(&dir).unwrap();
    for id in ["org.luma.Terminal", "org.gnome.Ptyxis"] {
        fs::write(
            dir.join(format!("{id}.desktop")),
            "[Desktop Entry]\nType=Application\nExec=true\nName=Terminal\n",
        )
        .unwrap();
    }
    let entries = || scan(std::slice::from_ref(&root), "en");
    assert_eq!(entries().len(), 2);
    assert_eq!(entries()[1].name, "Terminal (Ptyxis)");
    fs::remove_file(dir.join("org.luma.Terminal.desktop")).unwrap();
    assert_eq!(entries()[0].name, "Terminal");
    fs::remove_dir_all(root).unwrap();
}
