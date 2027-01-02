use std::{
    fs,
    path::{Path, PathBuf},
};
/// Folders the person's session defines, in sidebar order.
pub fn user_folders(home: &Path, config: &Path) -> Vec<(&'static str, PathBuf)> {
    let mut folders = defined(home, config);
    folders.retain(|(_, path)| path.is_dir());
    folders
}

/// A new account has none of these until some session creates them.
pub fn create_user_folders(home: &Path, config: &Path) {
    for (_, path) in defined(home, config) {
        if let Err(e) = fs::create_dir_all(&path) {
            eprintln!("Luma: {}: {e}", path.display());
        }
    }
}

/// Where each folder belongs. One set to the home folder is turned off.
fn defined(home: &Path, config: &Path) -> Vec<(&'static str, PathBuf)> {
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
        (path != home).then_some((key, path))
    })
    .collect()
}

#[cfg(test)]
mod creation {
    use super::*;

    #[::core::prelude::v1::test]
    fn missing_folders_are_created_where_the_session_says() {
        let home = std::env::temp_dir().join(format!("luma-folders-{}", std::process::id()));
        let config = home.join(".config");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("user-dirs.dirs"),
            "XDG_DOCUMENTS_DIR=\"$HOME/Documentos\"\nXDG_MUSIC_DIR=\"$HOME\"\n",
        )
        .unwrap();
        create_user_folders(&home, &config);
        assert!(home.join("Documentos").is_dir() && home.join("Pictures").is_dir());
        assert!(!home.join("Documents").exists() && !home.join("Music").exists());
        assert_eq!(user_folders(&home, &config).len(), 5);
        fs::remove_dir_all(home).unwrap();
    }
}
