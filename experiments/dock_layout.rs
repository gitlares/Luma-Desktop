//! Shared logical geometry for the shell layer, input region and glass.
pub const HEADROOM: i32 = 106;
pub const SIDE_LABEL: i32 = 130;
pub const PAD: i32 = 66;
pub const GUTTER: i32 = 8;
pub const RADIUS: f32 = 21.;
pub const PINS: [(char, &str); 6] = [
    ('F', "org.luma.Finder"),
    ('L', "org.luma.Applications"),
    ('N', "org.luma.Notes"),
    ('T', "org.gnome.Ptyxis"),
    ('C', "org.gnome.Calculator"),
    ('S', "org.luma.Settings"),
];

pub fn width(icon: i32) -> i32 {
    span(icon, PINS.len())
}
pub const MAX_ITEMS: usize = 32;
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
}
pub fn span(icon: i32, count: usize) -> i32 {
    (icon + 12) * count as i32 + 8 + PAD * 2
}
pub fn height(icon: i32) -> i32 {
    icon + 20 + HEADROOM + GUTTER
}

/// Shared bounds for the frosted shelf and pointer targets, in layer coordinates.
pub fn shelf(name: &str, w: i32, h: i32) -> Option<(i32, i32, i32, i32)> {
    let vertical = name.contains("left") || name.contains("right");
    let (long, deep) = if vertical { (h, w) } else { (w, h) };
    let extra = if vertical { SIDE_LABEL } else { 0 };
    let icon = deep - HEADROOM - GUTTER - extra - 20;
    if !(20..=72).contains(&icon) {
        return None;
    }
    let count = (long - 2 * PAD - 8) / (icon + 12);
    if !(1..=MAX_ITEMS as i32).contains(&count)
        || span(icon, count as usize) != long
        || height(icon) + extra != deep
    {
        return None;
    }
    Some(if vertical {
        (
            if name.contains("left") {
                GUTTER
            } else {
                HEADROOM + SIDE_LABEL
            },
            PAD,
            icon + 20,
            long - PAD * 2,
        )
    } else {
        (PAD, HEADROOM, long - PAD * 2, icon + 20)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry() {
        for n in 32..=72 {
            let (w, h) = (width(n), height(n));
            assert_eq!(
                shelf("luma-dock", w, h),
                Some((PAD, HEADROOM, w - 2 * PAD, n + 20))
            );
            assert_eq!(
                shelf("luma-dock-left", h + SIDE_LABEL, w),
                Some((GUTTER, PAD, n + 20, w - 2 * PAD))
            );
            assert_eq!(
                shelf("luma-dock-right", h + SIDE_LABEL, w),
                Some((HEADROOM + SIDE_LABEL, PAD, n + 20, w - 2 * PAD))
            );
        }
        assert_eq!(shelf("luma-dock", 13, 15), None);
    }
}
