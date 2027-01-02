//! Logical dimensions shared by the native clients and the compositor.
/// Menu bar height. macOS reserves 33 points on the reference notched display.
pub const BAR: i32 = 32;
pub const PDF_DIALOG: (i32, i32) = (594, 438);
pub const ABOUT: (i32, i32) = (300, 440);
pub const ALERT: (i32, i32) = (272, 236);
pub const FINDER: i32 = 186;
pub const NOTES: i32 = 213;
pub const SETTINGS: i32 = 232;
pub const WIDTH: i32 = 756;
pub fn settings_height(display: i32) -> i32 {
    (display - 140).clamp(420, 748)
}

pub const APP_WIDTH: i32 = 846;
pub fn app_height(display: i32) -> i32 {
    (display - 140).clamp(338, 580)
}
