use std::{
    fs,
    path::{Path, PathBuf},
};
/// Folders the person's session defines, in sidebar order.
pub fn user_folders(home: &Path, config: &Path) -> Vec<(&'static str, PathBuf)> {
    let text = fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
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
        (path != home && path.is_dir()).then_some((key, path))
    })
    .collect()
}
