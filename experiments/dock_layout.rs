//! Shared logical geometry for the shell layer, input region and glass.
pub const HEADROOM: i32 = 64;
pub const GUTTER: i32 = 18;
pub const RADIUS: f32 = 26.;
pub const PINS: [(char, &str); 5] = [
    ('F', "org.luma.Finder"),
    ('N', "org.luma.Notes"),
    ('T', "org.gnome.Ptyxis"),
    ('C', "org.gnome.Calculator"),
    ('S', "org.luma.Settings"),
];

pub fn width(icon: i32) -> i32 {
    (icon + 12) * PINS.len() as i32 + 8
}
pub fn height(icon: i32) -> i32 {
    icon + 20 + HEADROOM + GUTTER
}
