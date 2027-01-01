//! Logical dimensions shared by the native clients and the compositor.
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
