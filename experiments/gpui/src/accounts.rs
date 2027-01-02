//! Local accounts. Reading uses the system files that every program may read. Changes go
//! through AccountsService and `passwd`, which apply the system's PAM and polkit rules.
use super::*;
use std::{fs, path::Path, path::PathBuf};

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
const AUTOLOGIN: &str = "/etc/luma/autologin";
const AUTOLOGIN_UNIT: &str = "/usr/lib/systemd/system/luma-autologin@.service";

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
pub fn me() -> u32 {
    use std::os::unix::fs::MetadataExt;
    fs::metadata("/proc/self").map_or(u32::MAX, |m| m.uid())
}
/// Someone must always be able to administer the computer.
pub fn last_admin(all: &[Account], uid: u32) -> bool {
    !all.iter().any(|a| a.admin && a.uid != uid)
}
/// The account name macOS would propose: the full name in lowercase, without spaces or accents.
pub fn suggest(full: &str) -> String {
    let plain = |c: char| match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    };
    full.chars()
        .flat_map(char::to_lowercase)
        .map(plain)
        .filter(|c| c.is_ascii_alphanumeric())
        .skip_while(char::is_ascii_digit)
        .take(31)
        .collect()
}
pub fn valid_name(name: &str) -> bool {
    name.len() <= 31
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}
pub fn valid_full(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && name.len() <= 120 && !name.contains([':', ',', '=', '\\', '"'])
}

/// Only systems whose login screen belongs to Luma can change this.
pub fn autologin_available() -> bool {
    Path::new(AUTOLOGIN_UNIT).exists()
}
pub fn autologin() -> Option<String> {
    let name = match fs::read_to_string(AUTOLOGIN) {
        Ok(text) => text.trim().to_owned(),
        // Live media and older versions keep it in the login manager's own file.
        Err(_) => legacy(&fs::read_to_string("/etc/greetd/luma.toml").ok()?)?,
    };
    Some(name).filter(|n| !n.is_empty())
}
fn legacy(text: &str) -> Option<String> {
    let config: toml::Table = toml::from_str(text).ok()?;
    Some(config.get("initial_session")?.get("user")?.as_str()?.into())
}

/// A round picture, or the initial on a color that stays the same for each account.
pub fn avatar(account: &Account, size: f32) -> Div {
    const COLORS: [(u32, u32); 6] = [
        (0xf0a35e, 0xc8447e),
        (0x5ac4b6, 0x3267c9),
        (0x9a7bf0, 0x5b49c4),
        (0xf27d72, 0xb83a5e),
        (0x7fcf7a, 0x2b8a72),
        (0x8fa3bd, 0x4b5b78),
    ];
    let (top, bottom) = COLORS[account.uid as usize % COLORS.len()];
    let round = row()
        .flex_none()
        .size(px(size))
        .justify_center()
        .rounded_full()
        .overflow_hidden();
    if let Some(path) = &account.photo {
        return round.child(
            img(path.clone())
                .size(px(size))
                .rounded_full()
                .object_fit(ObjectFit::Cover),
        );
    }
    round
        .bg(linear_gradient(
            145.,
            linear_color_stop(rgb(top), 0.),
            linear_color_stop(rgb(bottom), 1.),
        ))
        .text_color(white())
        .text_size(px(size * 0.42))
        .line_height(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .child(
            account
                .full
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string(),
        )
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
    #[::core::prelude::v1::test]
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
        assert!(!last_admin(&all, 1000) && !last_admin(&all, 1003));
        assert!(last_admin(&all[..2], 1000) && !last_admin(&all[..2], 1001));
    }
    #[::core::prelude::v1::test]
    fn names() {
        assert_eq!(suggest("María José Núñez"), "mariajosenunez");
        assert_eq!(suggest("3 Ana-2"), "ana2");
        assert_eq!(suggest("日本"), "");
        for good in ["ana", "a-b_2"] {
            assert!(valid_name(good));
        }
        for bad in ["", "-a", "Ana", "a b", "2a", "a;b", "a/b", "ñu"] {
            assert!(!valid_name(bad), "{bad}");
        }
        assert!(valid_full("Ana López") && !valid_full(" ") && !valid_full("a:b"));
    }
    #[::core::prelude::v1::test]
    fn automatic_login_of_live_media() {
        let text = "[terminal]\nvt = 7\n[initial_session]\ncommand = \"x\"\nuser = \"luma\"\n";
        assert_eq!(legacy(text).as_deref(), Some("luma"));
        assert_eq!(legacy("[terminal]\nvt = 7\n"), None);
    }
}
