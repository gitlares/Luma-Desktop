//! Shared XDG discovery. Never evaluate Exec or launch processes here.
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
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
pub fn visit(roots: &[PathBuf], mut visit: impl FnMut(&str, String, PathBuf, &str)) {
    let mut seen = HashSet::new();
    for root in roots {
        let mut candidates = vec![];
        let dir = root.join("applications");
        files(&dir, &dir, &mut candidates);
        candidates.sort();
        for (id, file) in candidates {
            if !seen.insert(id.clone()) || !file.metadata().is_ok_and(|m| m.len() <= 256 * 1024) {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&file) {
                let class = text
                    .lines()
                    .skip_while(|s| s.trim() != "[Desktop Entry]")
                    .skip(1)
                    .take_while(|s| !s.trim().starts_with('['))
                    .find_map(|s| s.trim().strip_prefix("StartupWMClass="))
                    .unwrap_or("")
                    .to_owned();
                visit(id.trim_end_matches(".desktop"), class, file, &text);
            }
        }
    }
}
