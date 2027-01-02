//! CUPS 2.x backend. Only open a scheduler spool file and look up the
//! authenticated local account as root. Never interpret or regenerate a PDF.
use std::{
    env,
    ffi::{CStr, CString, OsStr},
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    process::ExitCode,
};

const MAX_JOB: u64 = 128 * 1024 * 1024;

fn user_home(name: &OsStr) -> io::Result<PathBuf> {
    let name = CString::new(name.as_bytes())?;
    // SAFETY: this executable is single-threaded. Copy the NSS data before
    // dropping every supplementary group and all three group and user IDs.
    unsafe {
        let pw = libc::getpwnam(name.as_ptr())
            .as_ref()
            .ok_or(ErrorKind::PermissionDenied)?;
        let (uid, gid) = (pw.pw_uid, pw.pw_gid);
        if !(1000..65534).contains(&uid) || gid == 0 || pw.pw_dir.is_null() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let home = PathBuf::from(OsStr::from_bytes(CStr::from_ptr(pw.pw_dir).to_bytes()));
        if !home.is_absolute() || home == Path::new("/") || libc::geteuid() != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if libc::setgroups(0, std::ptr::null()) != 0
            || libc::setresgid(gid, gid, gid) != 0
            || libc::setresuid(uid, uid, uid) != 0
            || libc::geteuid() != uid
        {
            return Err(io::Error::last_os_error());
        }
        if home.metadata()?.uid() != uid {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(home)
    }
}

fn spool(path: &Path, id: u32) -> io::Result<File> {
    // A no-filter job is normally passed as dNNNNN-NNN by cupsd.
    let prefix = format!("/var/spool/cups/d{id:05}-");
    let suffix = path
        .to_str()
        .and_then(|s| s.strip_prefix(&prefix))
        .ok_or(ErrorKind::InvalidInput)?;
    if suffix.len() != 3 || !suffix.bytes().all(|c| c.is_ascii_digit()) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let stat = file.metadata()?;
    if !stat.is_file() || stat.uid() != 0 || stat.len() > MAX_JOB {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(file)
}

fn title(text: &str) -> String {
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

fn publish(folder: &Path, id: u32, name: &str, mut input: impl Read) -> io::Result<()> {
    let mut header = [0; 5];
    input.read_exact(&mut header)?;
    if &header != b"%PDF-" {
        return Err(ErrorKind::InvalidData.into());
    }
    match fs::DirBuilder::new().mode(0o700).create(folder) {
        Ok(()) => (),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e),
    }
    let dir = folder.symlink_metadata()?;
    // SAFETY: geteuid takes no arguments and cannot fail.
    if !dir.is_dir() || dir.uid() != unsafe { libc::geteuid() } || dir.mode() & 0o022 != 0 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let tmp = folder.join(format!(".luma-{id}-{}.tmp", std::process::id()));
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| {
        output.write_all(&header)?;
        let n = io::copy(&mut input.take(MAX_JOB + 1), &mut output)?;
        if n == 0 || n + 5 > MAX_JOB {
            return Err(ErrorKind::InvalidData.into());
        }
        output.sync_all()?;
        let stem = title(name);
        for index in 1..=1000 {
            let file = if index == 1 {
                format!("{stem}.pdf")
            } else {
                format!("{stem} ({index}).pdf")
            };
            match fs::hard_link(&tmp, folder.join(file)) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                other => return other,
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    })();
    let _ = fs::remove_file(tmp);
    result
}

fn run() -> io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    if args.len() == 1 {
        return Ok(());
    } // no discovery or network advertising
    if !(6..=7).contains(&args.len())
        || env::var("DEVICE_URI").as_deref() != Ok("lumapdf:/")
        || env::var("CONTENT_TYPE").as_deref() != Ok("application/pdf")
        || env::var("FINAL_CONTENT_TYPE").as_deref() != Ok("application/pdf")
    {
        return Err(ErrorKind::InvalidInput.into());
    }
    let id = args[1]
        .to_str()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|id| *id > 0)
        .ok_or(ErrorKind::InvalidInput)?;
    let input = args.get(6).map(|p| spool(Path::new(p), id)).transpose()?;
    let folder = user_home(&args[2])?.join("PDF");
    let name = args[3].to_string_lossy();
    match input {
        Some(file) => publish(&folder, id, &name, file),
        None => publish(&folder, id, &name, io::stdin().lock()),
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ERROR: Luma PDF: {e}");
            ExitCode::from(5)
        } // CUPS_BACKEND_CANCEL
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_names() {
        assert_eq!(title("../../Informe.PDF"), "Informe");
        assert_eq!(title(".."), "Luma PDF");
        assert_eq!(title("a\nb"), "a_b");
        assert!(title(&"á".repeat(200)).len() <= 160);
    }
    #[test]
    fn rejects_unrelated_input() {
        assert!(spool(Path::new("/etc/passwd"), 2).is_err());
        assert!(spool(Path::new("/var/spool/cups/d00002-../"), 2).is_err());
    }
    #[test]
    fn private_and_exclusive() {
        let dir = env::temp_dir().join(format!("luma-print-{}", std::process::id()));
        let pdf = b"%PDF-1.7\n%%EOF";
        assert!(publish(&dir, 1, "bad", &b"hello"[..]).is_err());
        for id in [1, 2] {
            publish(&dir, id, "Demo", &pdf[..]).unwrap()
        }
        for file in ["Demo.pdf", "Demo (2).pdf"] {
            let path = dir.join(file);
            assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
            assert_eq!(fs::read(path).unwrap(), pdf);
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
