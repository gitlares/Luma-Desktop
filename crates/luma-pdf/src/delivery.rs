//! Byte-preserving delivery of application print output. No PDF engines.
use std::ffi::OsStr;
use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
pub const MAX_JOB: u64 = crate::protocol::MAX_FILE;
pub fn title(text: &str) -> String {
    let name = Path::new(text)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("");
    let name = if name.to_ascii_lowercase().ends_with(".pdf") {
        &name[..name.len() - 4]
    } else {
        name
    };
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " .-_()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .scan(0, |len, c| {
            *len += c.len_utf8();
            (*len <= 160).then_some(c)
        })
        .collect();
    let safe = safe.trim_matches([' ', '.']);
    if safe.is_empty() {
        "Luma PDF".to_owned()
    } else {
        safe.to_owned()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Revision(u64, u64, i64, i64, u64);

/// Private to the session. Never accept this path from a portal client.
#[derive(Debug)]
pub struct Destination {
    path: PathBuf,
    folder: (u64, u64),
    original: Option<Revision>,
}

impl Destination {
    pub fn inspect(path: PathBuf) -> io::Result<Self> {
        let parent = path.parent().ok_or(ErrorKind::InvalidInput)?.metadata()?;
        if !parent.is_dir()
            || !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            return Err(ErrorKind::InvalidInput.into());
        }
        let original = match path.symlink_metadata() {
            Ok(m) if m.is_file() => Some(Revision(
                m.dev(),
                m.ino(),
                m.ctime(),
                m.ctime_nsec(),
                m.len(),
            )),
            Ok(_) => return Err(ErrorKind::InvalidInput.into()),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        Ok(Self {
            path,
            folder: (parent.dev(), parent.ino()),
            original,
        })
    }
    pub fn exists(&self) -> bool {
        self.original.is_some()
    }
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Confirm replacement in the UI before passing true. A prepared portal
    /// job may arrive minutes later, so check the selection again at commit.
    pub fn save(
        &self,
        mut input: impl Read,
        bytes: u64,
        replace: bool,
        cancelled: impl Fn() -> bool,
    ) -> io::Result<()> {
        if self.exists() && !replace {
            return Err(ErrorKind::AlreadyExists.into());
        }
        if !(6..=MAX_JOB).contains(&bytes) {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut head = [0; 5];
        input.read_exact(&mut head)?;
        if &head != b"%PDF-" {
            return Err(ErrorKind::InvalidData.into());
        }
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let tmp = self.path.with_file_name(format!(
            ".luma-print-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            out.write_all(&head)?;
            let n = io::copy(&mut input.take(bytes - 5), &mut out)?;
            if n != bytes - 5 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            out.sync_all()?;
            if cancelled() {
                return Err(ErrorKind::Interrupted.into());
            }
            let current = Self::inspect(self.path.clone())?;
            if current.folder != self.folder || current.original != self.original {
                return Err(ErrorKind::AlreadyExists.into());
            }
            if self.exists() {
                fs::rename(&tmp, &self.path)
            } else {
                fs::hard_link(&tmp, &self.path)
            }
        })();
        if result.is_err() || !self.exists() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmation_is_specific_to_the_selected_file() {
        let folder = std::env::temp_dir().join(format!("pdf-destination-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("Prueba.pdf");
        let pdf = b"%PDF-1.7\n%%EOF";
        let dest = Destination::inspect(path.clone()).unwrap();
        let save =
            |d: &Destination, yes, cancel| d.save(&pdf[..], pdf.len() as u64, yes, || cancel);
        assert!(save(&dest, false, true).is_err());
        assert!(!path.exists());
        assert!(dest.save(&pdf[..], 100, false, || false).is_err());
        save(&dest, false, false).unwrap();
        assert!(save(&dest, true, false).is_err());
        let old = Destination::inspect(path.clone()).unwrap();
        assert!(save(&old, false, false).is_err());
        fs::write(&path, b"changed").unwrap();
        assert!(save(&old, true, false).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"changed");
        save(&Destination::inspect(path.clone()).unwrap(), true, false).unwrap();
        assert_eq!(fs::read(&path).unwrap(), pdf);
        let link = folder.join("link.pdf");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(Destination::inspect(link).is_err());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(folder).unwrap();
    }
}
