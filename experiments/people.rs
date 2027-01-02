//! Local accounts, as every program may read them. Shared by the desktop, the login screen and
//! the lock screen, so that a person looks the same everywhere.
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub name: String,
    pub full: String,
    pub uid: u32,
    pub admin: bool,
    pub photo: Option<PathBuf>,
}
/// Where AccountsService keeps pictures, so that the login screen can show them.
const PHOTOS: &str = "/var/lib/AccountsService/icons";

impl Account {
    /// The gradient behind the initial, from top to bottom. It never changes for an account.
    pub fn colors(&self) -> (u32, u32) {
        const COLORS: [(u32, u32); 6] = [
            (0xf0a35e, 0xc8447e),
            (0x5ac4b6, 0x3267c9),
            (0x9a7bf0, 0x5b49c4),
            (0xf27d72, 0xb83a5e),
            (0x7fcf7a, 0x2b8a72),
            (0x8fa3bd, 0x4b5b78),
        ];
        COLORS[self.uid as usize % COLORS.len()]
    }
    pub fn initial(&self) -> String {
        self.full.chars().next().unwrap_or('?').to_uppercase().to_string()
    }
}
pub fn list() -> Vec<Account> {
    let read = |path| fs::read_to_string(path).unwrap_or_default();
    let mut all = parse(
        &read("/etc/passwd"),
        &read("/etc/group"),
        &read("/etc/login.defs"),
    );
    for account in &mut all {
        account.photo = Some(Path::new(PHOTOS).join(&account.name)).filter(|p| p.is_file());
    }
    all
}
fn parse(passwd: &str, group: &str, defs: &str) -> Vec<Account> {
    let limit = |key: &str, or: u32| {
        defs.lines()
            .filter_map(|l| l.trim().strip_prefix(key))
            .filter(|rest| rest.starts_with(char::is_whitespace))
            .find_map(|v| v.trim().parse().ok())
            .unwrap_or(or)
    };
    let (min, max) = (limit("UID_MIN", 1000), limit("UID_MAX", 60000));
    let (mut gid, mut members) = ("", "");
    for line in group.lines() {
        let f: Vec<_> = line.split(':').collect();
        if f.len() == 4 && f[0] == "sudo" {
            (gid, members) = (f[2], f[3]);
        }
    }
    let mut all: Vec<Account> = passwd
        .lines()
        .filter_map(|line| {
            let f: Vec<_> = line.split(':').collect();
            let uid = f.get(2)?.parse().ok()?;
            let shell = *f.get(6)?;
            if !(min..=max).contains(&uid) || shell.ends_with("/nologin") || shell.ends_with("/false")
            {
                return None;
            }
            let full = f[4].split(',').next().unwrap_or_default().trim();
            Some(Account {
                name: f[0].into(),
                full: if full.is_empty() { f[0] } else { full }.into(),
                uid,
                admin: f[3] == gid || members.split(',').any(|m| m == f[0]),
                photo: None,
            })
        })
        .collect();
    all.sort_by_key(|a| a.uid);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
        nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\n\
        ana:x:1001:1001:Ana López,,,:/home/ana:/bin/bash\n\
        daniel:x:1000:1000:Daniel:/home/daniel:/bin/bash\n\
        svc:x:1002:1002::/srv:/bin/false\n\
        bo:x:1003:27::/home/bo:/bin/sh\nbroken";
    #[test]
    fn people_only() {
        let all = parse(PASSWD, "adm:x:4:ana\nsudo:x:27:daniel", "UID_MIN\t 1000\n#UID_MAX 5");
        let seen: Vec<_> = all
            .iter()
            .map(|a| (a.name.as_str(), a.full.as_str(), a.admin))
            .collect();
        assert_eq!(
            seen,
            [
                ("daniel", "Daniel", true),
                ("ana", "Ana López", false),
                ("bo", "bo", true)
            ]
        );
    }
}
