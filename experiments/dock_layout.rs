//! Shared logical geometry for the shell layer, input region and glass.
pub const HEADROOM: i32 = 106;
pub const SIDE_LABEL: i32 = 130;
// A three-slot cosine wave adds at most 3 * (96 - 20) units overall,
// with a small allowance for rounding. Reserve half at each end.
pub const PAD: i32 = 116;
pub const END_INSET: i32 = 6;
pub const MIN_SIZE: i32 = 20;
pub const SLOT_GAP: i32 = 2;
const DEPTH_INSET: i32 = 14;

pub const fn pitch(icon: i32) -> i32 {
    icon + SLOT_GAP
}

pub const fn thickness(icon: i32) -> i32 {
    icon + DEPTH_INSET
}

pub const GUTTER: i32 = 5;
/// Room for a line between groups: kept applications, the ones only running,
/// then folders and the Trash. Two stay under the smallest pitch, so the item
/// count can still be read from a length.
pub const SEPARATOR: i32 = 10;
pub const RADIUS: f32 = 15.;
pub const PINS: [(char, &str); 6] = [
    ('F', "org.luma.Finder"),
    ('L', "org.luma.Applications"),
    ('N', "org.luma.Notes"),
    ('T', "org.luma.Terminal"),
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
    pitch(icon) * count as i32 + 2 * (END_INSET + PAD)
}
pub fn height(icon: i32) -> i32 {
    thickness(icon) + HEADROOM + GUTTER
}

/// Shared bounds for the frosted shelf and pointer targets, in layer coordinates.
pub fn shelf(name: &str, w: i32, h: i32) -> Option<(i32, i32, i32, i32)> {
    let vertical = name.contains("left") || name.contains("right");
    let (long, deep) = if vertical { (h, w) } else { (w, h) };
    let extra = if vertical { SIDE_LABEL } else { 0 };
    let icon = deep - HEADROOM - GUTTER - extra - DEPTH_INSET;
    if !(MIN_SIZE..=72).contains(&icon) {
        return None;
    }
    let count = (long - 2 * (PAD + END_INSET)) / pitch(icon);
    if !(1..=MAX_ITEMS as i32).contains(&count)
        || ![0, SEPARATOR, 2 * SEPARATOR].contains(&(long - span(icon, count as usize)))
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
            thickness(icon),
            long - PAD * 2,
        )
    } else {
        (PAD, HEADROOM, long - PAD * 2, thickness(icon))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_profile() {
        assert_eq!((pitch(35), thickness(35), GUTTER), (37, 49, 5));
        assert_eq!(width(35) - 2 * PAD, 234);
    }

    #[test]
    fn geometry() {
        for n in MIN_SIZE..=72 {
            let (w, h) = (width(n), height(n));
            assert_eq!(
                shelf("luma-dock", w, h),
                Some((PAD, HEADROOM, w - 2 * PAD, thickness(n)))
            );
            assert_eq!(
                shelf("luma-dock-left", h + SIDE_LABEL, w),
                Some((GUTTER, PAD, thickness(n), w - 2 * PAD))
            );
            assert_eq!(
                shelf("luma-dock-right", h + SIDE_LABEL, w),
                Some((HEADROOM + SIDE_LABEL, PAD, thickness(n), w - 2 * PAD))
            );
        }
        assert_eq!(shelf("luma-dock", 13, 15), None);
    }
}
