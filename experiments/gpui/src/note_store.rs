//! One writer per user data directory, including across graphical sessions.
use super::{Desk, Note, Role, ui};
use gpui::Context;
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    sync::Arc,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Notebook {
    version: u32,
    notes: Vec<Note>,
    index: usize,
}

pub(super) struct Store {
    dir: PathBuf,
    _lock: File,
}

fn invalid() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidData)
}

impl Store {
    fn open(dir: PathBuf) -> io::Result<(Self, Option<Notebook>)> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(dir.join("writer.lock"))?;
        lock.try_lock().map_err(io::Error::from)?;
        let path = dir.join("notes.toml");
        let book = match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
            Ok(meta) => {
                if !meta.is_file() {
                    return Err(invalid());
                }
                let data = fs::read_to_string(path)?;
                let book: Notebook = toml::from_str(&data).map_err(|_| invalid())?;
                if book.version != 1 || book.index >= book.notes.len() {
                    return Err(invalid());
                }
                Some(book)
            }
        };
        Ok((Self { dir, _lock: lock }, book))
    }

    fn save(&self, book: Notebook) -> io::Result<()> {
        let data = toml::to_string(&book).map_err(|_| invalid())?;
        let tmp = self.dir.join(".notes.tmp");
        // A killed writer may leave an incomplete snapshot. Never truncate the live file.
        match fs::remove_file(&tmp) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
        fs::rename(tmp, self.dir.join("notes.toml"))?;
        File::open(&self.dir)?.sync_all()
    }
}

#[derive(Default, PartialEq)]
pub(super) enum Status {
    #[default]
    Ready,
    Saved,
    Saving,
    Pending,
    Failed,
    Unavailable,
}

impl Desk {
    pub(super) fn load_notes(&mut self) {
        if self.role != Role::Notes {
            return;
        }
        let root = |key| {
            env::var_os(key)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let path = root("XDG_DATA_HOME").or_else(|| root("HOME").map(|p| p.join(".local/share")));
        match path
            .ok_or_else(invalid)
            .and_then(|dir| Store::open(dir.join("luma/notes")))
        {
            Ok((store, book)) => {
                self.store = Some(Arc::new(store));
                self.save_status = Status::Ready;
                if let Some(book) = book {
                    self.notes = book.notes;
                    self.index = book.index;
                    self.reset_edit();
                    self.save_status = Status::Saved;
                }
            }
            Err(e) => {
                eprintln!("Notes: cannot open notebook: {e}");
                self.save_status = Status::Unavailable;
            }
        }
    }

    pub(super) fn note_status(&self) -> &'static str {
        let l = ui();
        match self.save_status {
            Status::Ready if self.store.is_none() => &l.session,
            Status::Ready => &l.notes_local,
            Status::Saved => &l.notes_saved,
            Status::Saving | Status::Pending => &l.notes_saving,
            Status::Failed => &l.notes_failed,
            Status::Unavailable => &l.notes_unavailable,
        }
    }

    // Keep at most one snapshot in flight and coalesce edits while it is written.
    pub(super) fn save_notes(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.store.clone() else {
            return;
        };
        if matches!(self.save_status, Status::Saving | Status::Pending) {
            self.save_status = Status::Pending;
            return;
        }
        self.save_status = Status::Saving;
        let book = Notebook {
            version: 1,
            notes: self.notes.clone(),
            index: self.index,
        };
        let write = cx
            .background_executor()
            .spawn(async move { store.save(book) });
        cx.spawn(async move |desk, cx| {
            let result = write.await;
            let _ = desk.update(cx, |d, cx| {
                let pending = d.save_status == Status::Pending;
                d.save_status = match result {
                    Ok(()) => Status::Saved,
                    Err(e) => {
                        eprintln!("Notes: cannot save notebook: {e}");
                        Status::Failed
                    }
                };
                if pending {
                    d.save_notes(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn book(text: &str) -> Notebook {
        Notebook {
            version: 1,
            index: 1,
            notes: vec![
                Note {
                    body: String::new(),
                },
                Note { body: text.into() },
            ],
        }
    }

    #[test]
    fn title_and_preview_follow_edits() {
        let mut note = Note {
            body: "Luz ☀\n\nUna tarde\nOtra".into(),
        };
        assert_eq!(note.summary(), ("Luz ☀", "Una tarde"));
        note.body.replace_range(..3, "Sol");
        assert_eq!(note.summary(), ("Sol ☀", "Una tarde"));
        note.body.clear();
        assert_eq!(note.summary().0, ui().new_note);
    }

    #[test]
    fn restart_and_failed_write() {
        let dir = env::temp_dir().join(format!("luma-test-notes-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let open = || Store::open(dir.clone());
        let (store, initial) = open().unwrap();
        assert!(initial.is_none());
        assert!(open().is_err());
        let text = "Árbol 😄\n\"uno\"\r\ndos";
        store.save(book(text)).unwrap();
        let path = dir.join("notes.toml");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let tmp = dir.join(".notes.tmp");
        fs::create_dir(&tmp).unwrap();
        assert!(store.save(book("failed")).is_err());
        fs::remove_dir(&tmp).unwrap();
        fs::write(&tmp, b"incomplete").unwrap();
        drop(store);
        let (store, data) = open().unwrap();
        let data = data.unwrap();
        assert_eq!(data.index, 1);
        assert_eq!(data.notes[1].body, text);
        assert!(data.notes[0].body.is_empty());
        store.save(book("retry")).unwrap();
        drop(store);
        assert_eq!(open().unwrap().1.unwrap().notes[1].body, "retry");
        for bad in [
            "broken",
            "version = 1\nindex = 0\nnotes = []",
            "version = 2\nindex = 0\nnotes = [{body='b'}]",
        ] {
            fs::write(&path, bad).unwrap();
            assert!(open().is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), bad);
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
