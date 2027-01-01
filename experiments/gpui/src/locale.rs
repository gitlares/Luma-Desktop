//! One immutable message catalog per session, loaded before rendering.
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Messages {
    pub title: String,
    pub notes: String,
    pub file: String,
    pub view: String,
    pub window: String,
    pub show_notes: String,
    pub show_calculator: String,
    pub fault: String,
    pub restart: String,
    pub new_note: String,
    pub reading: String,
    pub close_window: String,
    pub sidebar: String,
    pub minimize: String,
    pub fullscreen: String,
    pub calculator: String,
    pub close: String,
    pub zoom: String,
    pub read: String,
    pub session: String,
    pub no_text: String,
    pub footer: String,
    pub clock_off: String,
    pub plugin_off: String,
    pub note: String,
    pub words: String,
    pub word: String,
    pub duration: String,
    pub welcome: String,
    pub intro: String,
    pub keys: String,
    pub tips: String,
    pub plugins: String,
    pub about: String,
    pub date_format: String,
    pub days: [String; 7],
}

const EN: &str = include_str!("../locales/en.toml");
const ES: &str = include_str!("../locales/es.toml");

fn select(locale: &str) -> &'static str {
    match locale.split(['-', '_', '.', '@']).next() {
        Some(lang) if lang.eq_ignore_ascii_case("es") => ES,
        _ => EN,
    }
}

pub fn ui() -> &'static Messages {
    static CATALOG: OnceLock<Messages> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let name = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|key| std::env::var(key).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default();
        toml::from_str(select(&name)).expect("invalid bundled translation")
    })
}

#[test]
fn catalogs_and_fallbacks() {
    for (locale, notes) in [
        ("en_US.UTF-8", "Notes"),
        ("C", "Notes"),
        ("", "Notes"),
        ("fr", "Notes"),
        ("es-MX", "Notas"),
        ("es_ES.UTF-8", "Notas"),
    ] {
        let m: Messages = toml::from_str(select(locale)).unwrap();
        assert_eq!(m.notes, notes);
        assert!(m.days.iter().all(|day| !day.is_empty()));
    }
}
