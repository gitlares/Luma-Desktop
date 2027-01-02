//! Local accounts. Reading uses the system files that every program may read. Changes go
//! through AccountsService and `passwd`, which apply the system's PAM and polkit rules.
use super::*;
pub use people::{Account, list};
use std::{fs, path::Path};

const AUTOLOGIN: &str = "/etc/luma/autologin";
const AUTOLOGIN_UNIT: &str = "/usr/lib/systemd/system/luma-autologin@.service";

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
    let (top, bottom) = account.colors();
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
        .child(account.initial())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn someone_stays_administrator() {
        let person = |uid, admin| Account {
            name: String::new(),
            full: String::new(),
            uid,
            admin,
            photo: None,
        };
        let all = [person(1000, true), person(1001, false), person(1003, true)];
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
