//! One immutable message catalog per session, loaded before rendering.
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Messages {
    pub keep_dock: String,
    pub remove_dock: String,
    pub categories: [String; 9],
    pub appearance: String,
    pub light: String,
    pub dark: String,
    pub automatic: String,
    pub theme: String,
    pub color: String,
    pub local_account: String,
    pub glass_label: String,
    pub clear_tint: String,
    pub strong_tint: String,
    pub window_style: String,
    pub notifications: String,
    pub no_notifications: String,
    pub clear_all: String,
    pub months: [String; 12],
    pub settings: String,
    pub wallpaper: String,
    pub original: String,
    pub magnolia: String,
    pub eclipse: String,
    pub indigo: String,
    pub wall_loading: String,
    pub wall_unavailable: String,
    pub wall_applying: String,
    pub wall_error: String,
    pub wall_scope: String,
    pub search: String,
    pub desktop_dock: String,
    pub menu_bar: String,
    pub network: String,
    pub connected: String,
    pub offline: String,
    pub unknown: String,
    pub refresh: String,
    pub date: String,
    pub day: String,
    pub dock_size: String,
    pub no_results: String,
    pub clock: String,
    pub failed: String,
    pub network_settings: String,
    pub status: String,
    pub snapshot: String,

    pub title: String,
    pub notes: String,
    pub file: String,
    pub view: String,
    pub window: String,
    pub fault: String,
    pub restart: String,
    pub new_note: String,
    pub reading: String,
    pub close_window: String,
    pub sidebar: String,
    pub minimize: String,
    pub fullscreen: String,
    pub calculator: String,
    pub terminal: String,
    pub applications: String,
    pub open_application: String,
    pub launch_failed: String,
    pub magnify: String,
    pub autohide: String,
    pub indicators: String,
    pub bounce: String,
    pub peak: String,
    pub placement: String,
    pub left_edge: String,
    pub bottom_edge: String,
    pub right_edge: String,
    pub nearby: String,
    pub wifi_none: String,
    pub join: String,
    pub net_cancel: String,
    pub wifi_password: String,
    pub net_busy: String,
    pub net_error: String,
    pub net_other: String,
    pub net_open: String,
    pub net_local: String,
    pub net_ready: String,
    pub loading: String,
    pub finder: String,
    pub home: String,
    pub quick_look: String,
    pub empty_folder: String,
    pub unreadable: String,
    pub no_preview: String,
    pub space_preview: String,
    pub favorites: String,
    pub reduce_motion: String,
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
    pub switch_desktops: String,
    pub switch_apps: String,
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

pub fn language() -> &'static str {
    let name = ["LUMA_LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    if select(&name) == ES { "es" } else { "en" }
}
pub fn ui() -> &'static Messages {
    static CATALOG: OnceLock<Messages> = OnceLock::new();
    CATALOG.get_or_init(|| toml::from_str(select(language())).expect("invalid bundled translation"))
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
