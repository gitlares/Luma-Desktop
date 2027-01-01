//! Output policy, independent of the Linux seat adapter.
use super::Result;
pub fn dimensions(s: &str) -> Result<(i32, i32)> {
    let (x, y) = s.split_once('x').ok_or("Expected WIDTHxHEIGHT")?;
    let size = (x.parse()?, y.parse()?);
    if !(1..=16384).contains(&size.0)
        || !(1..=16384).contains(&size.1)
        || size.0 * size.1 > 40_000_000
    {
        return Err("Unsupported framebuffer size".into());
    }
    Ok(size)
}
#[cfg(any(feature = "monitor", test))]
pub fn automatic_scale(size: (i32, i32), mm: (i32, i32)) -> f64 {
    let (w, h) = size;
    if mm.0 <= 0 || mm.1 <= 0 {
        return 1.;
    }
    let dpi = (w as f64 / mm.0 as f64).min(h as f64 / mm.1 as f64) * 25.4;
    [2., 1.75, 1.5, 1.25]
        .into_iter()
        .find(|&scale| dpi >= scale * 93. && w as f64 / scale >= 1024. && h as f64 / scale >= 680.)
        .unwrap_or(1.)
}
#[cfg(any(feature = "monitor", test))]
#[derive(Clone, Copy)]
pub struct Candidate {
    pub size: (i32, i32),
    pub mhz: i32,
    pub preferred: bool,
    pub progressive: bool,
}
#[cfg(any(feature = "monitor", test))]
pub fn choose(
    modes: impl Iterator<Item = Candidate>,
    size: Option<(i32, i32)>,
    hz: Option<u32>,
) -> Option<usize> {
    modes
        .enumerate()
        .filter(|(_, m)| {
            m.mhz > 0
                && size.is_none_or(|s| s == m.size)
                && hz.is_none_or(|h| h == (m.mhz as u32 + 500) / 1000)
        })
        .max_by_key(|(_, m)| {
            (
                m.preferred,
                m.progressive,
                i64::from(m.size.0) * i64::from(m.size.1),
                m.mhz,
            )
        })
        .map(|(i, _)| i)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_and_explicit() {
        let native = Candidate {
            size: (2560, 1600),
            mhz: 59940,
            preferred: true,
            progressive: true,
        };
        let other = Candidate {
            size: (1920, 1080),
            mhz: 75000,
            preferred: false,
            ..native
        };
        let modes = [other, native];
        assert_eq!(choose(modes.into_iter(), None, None), Some(1));
        assert_eq!(choose(modes.into_iter(), None, Some(60)), Some(1));
        assert_eq!(
            choose(modes.into_iter(), Some(other.size), Some(75)),
            Some(0)
        );
        assert_eq!(choose(modes.into_iter(), Some(native.size), Some(75)), None);
        assert_eq!(choose([].into_iter(), None, None), None);
    }
    #[test]
    fn scale_and_sizes() {
        assert_eq!(dimensions("2560x1600").unwrap(), (2560, 1600));
        for invalid in ["0x0", "99999x1080", "16384x16384", "bad"] {
            assert!(dimensions(invalid).is_err())
        }
        assert_eq!(automatic_scale((2560, 1600), (286, 179)), 2.);
        assert_eq!(automatic_scale((1920, 1080), (510, 290)), 1.);
        assert_eq!(automatic_scale((2560, 1600), (0, 0)), 1.);
    }
}
