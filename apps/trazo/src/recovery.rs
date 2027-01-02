//! Private snapshot per window. A lock distinguishes live editors from abandoned drafts.
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::SystemTime,
};
const LIMIT: u64 = 16 * 1024 * 1024;

pub struct Draft {
    path: PathBuf,
    _lock: File,
}

pub fn directory() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"))
        })?;
    Some(state.join("luma/trazo"))
}
fn private_dir(dir: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(dir)?;
    let meta = fs::symlink_metadata(dir)?;
    if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}
fn locked_file(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .mode(0o600)
        .create_new(true)
        .open(path)?;
    file.try_lock().map_err(io::Error::from)?;
    Ok(file)
}
impl Draft {
    pub fn create(dir: &Path) -> io::Result<Self> {
        private_dir(dir)?;
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = dir.join(format!("draft-{stamp}-{}.json", std::process::id()));
        let lock = locked_file(&path)?;
        Ok(Self { path, _lock: lock })
    }
    pub fn snapshot(&mut self, data: &str) -> io::Result<()> {
        if data.len() as u64 > LIMIT {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        let tmp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = locked_file(&tmp)?;
        let result = (|| {
            file.write_all(data.as_bytes())?;
            file.sync_all()?;
            fs::rename(&tmp, &self.path)?;
            self._lock = file;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    pub fn remove(&self) -> io::Result<()> {
        fs::remove_file(&self.path)
    }
    pub fn latest(dir: &Path, config: &gpdoc::EditorConfig) -> Option<(Self, String)> {
        if !dir.exists() {
            return None;
        }
        private_dir(dir).ok()?;
        let mut candidates: Vec<_> = fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name();
                let name = name.to_str()?;
                if !name.starts_with("draft-")
                    || !name.ends_with(".json")
                    || !entry.file_type().ok()?.is_file()
                {
                    return None;
                }
                let meta = entry.metadata().ok()?;
                if meta.len() == 0 || meta.len() > LIMIT {
                    return None;
                }
                Some((meta.modified().ok()?, entry.path()))
            })
            .collect();
        candidates.sort_unstable();
        candidates.into_iter().rev().find_map(|(_, path)| {
            let file = OpenOptions::new().read(true).write(true).open(&path).ok()?;
            file.try_lock().ok()?;
            let mut data = String::new();
            (&file).take(LIMIT + 1).read_to_string(&mut data).ok()?;
            gpdoc::Editor::from_json(config, &data).ok()?;
            Some((Self { path, _lock: file }, data))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_recover_abandoned_complete_documents() {
        let dir = std::env::temp_dir().join(format!(
            "trazo-drafts-{}-{:?}",
            std::process::id(),
            SystemTime::now()
        ));
        let cfg = crate::config();
        let mut e = gpdoc::Editor::from_config(&cfg).unwrap();
        e.insert_text("¡Recuperado!").unwrap();
        let expected = e.document().to_json().unwrap();
        let mut draft = Draft::create(&dir).unwrap();
        draft.snapshot(&expected).unwrap();
        assert_eq!(
            fs::metadata(&draft.path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(Draft::latest(&dir, &cfg).is_none());
        drop(draft);
        fs::write(dir.join("draft-incomplete.json"), "{").unwrap();
        let (restored, data) = Draft::latest(&dir, &cfg).unwrap();
        assert_eq!(data, expected);
        restored.remove().unwrap();
        assert!(Draft::latest(&dir, &cfg).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
