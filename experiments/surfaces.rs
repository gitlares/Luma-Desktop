//! Logical dimensions shared by the native clients and the compositor.
/// Menu bar height. macOS reserves 33 points on the reference notched display.
pub const BAR: i32 = 32;
/// Keep print actions above the resting Dock, including at fractional scale.
pub const PRINT_BOTTOM: i32 = 86;
pub fn print_size(width: i32, height: i32) -> (i32, i32) {
    ((width - 16).clamp(680, 748), (height - BAR - PRINT_BOTTOM - 8).clamp(390, 576))
}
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
