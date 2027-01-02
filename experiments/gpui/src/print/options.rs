//! Print layout belongs to the producer before rendering, or to the actual
//! printer for a completed job. Never transform the bytes of a saved PDF.
#[derive(Clone, Debug, Default)]
pub(super) struct Options {
    pub paper: usize,
    pub orientation: usize,
    pub pages: String,
    pub copies: u8,
    pub sides: usize,
    pub color: usize,
    pub per_sheet: usize,
    pub scale: usize,
}

pub(super) const MEDIA: [(&str, f64, f64); 4] = [
    ("", 0., 0.),
    ("A4", 210., 297.),
    ("Letter", 215.9, 279.4),
    ("Legal", 215.9, 355.6),
];
pub(super) const SCALE: [u32; 5] = [0, 75, 90, 100, 125];
pub(super) const LAYOUT: [u8; 5] = [0, 1, 2, 4, 6];
impl Options {
    pub fn native_defaults() -> Self {
        Self {
            copies: 1,
            paper: 2,
            orientation: 1,
            scale: 3,
            per_sheet: 1,
            ..Self::default()
        }
    }
    pub fn native(&self) -> Option<luma_pdf::print::Layout> {
        use luma_pdf::print::{Layout, Paper};
        let ranges = self.ranges(false)?;
        let mut pages = Vec::new();
        for item in ranges.split(',').filter(|s| !s.is_empty()) {
            let (a, b) = item.split_once('-').unwrap_or((item, item));
            pages.push((a.parse().ok()?, b.parse().ok()?));
        }
        Some(Layout {
            paper: match self.paper {
                1 => Paper::A4,
                3 => Paper::Legal,
                _ => Paper::Letter,
            },
            landscape: self.orientation == 2,
            scale: if self.scale == 0 {
                100
            } else {
                SCALE[self.scale] as u8
            },
            per_sheet: LAYOUT[self.per_sheet].max(1),
            monochrome: self.color == 2,
            pages,
        })
    }
    // The producer already applied the page selection, rotation and imposition.
    pub fn composed(mut self) -> Self {
        self.pages.clear();
        self.orientation = 0;
        self.scale = 0;
        self.per_sheet = 0;
        self
    }

    /// CUPS counts from one. GTK ranges count from zero.
    pub fn ranges(&self, gtk: bool) -> Option<String> {
        if self.pages.trim().is_empty() {
            return Some(String::new());
        }
        if self.pages.len() > 128 {
            return None;
        }
        let number = |s: &str| {
            let s = s.trim();
            if !s.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            s.parse::<u32>().ok().filter(|n| (1..=99999).contains(n))
        };
        let mut prev = 0;
        let mut out = Vec::new();
        let pages = self.pages.replace('–', "-");
        for item in pages.split(',') {
            let (a, b) = item.split_once('-').unwrap_or((item, item));
            let (a, b) = (number(a)?, number(b)?);
            if a <= prev || b < a {
                return None;
            }
            prev = b;
            let base = u32::from(gtk);
            out.push(if a == b {
                (a - base).to_string()
            } else {
                format!("{}-{}", a - base, b - base)
            });
        }
        Some(out.join(","))
    }

    pub fn lp_args(&self) -> Vec<String> {
        let mut args = vec!["-n".into(), self.copies.max(1).to_string()];
        if let Some(r) = self.ranges(false).filter(|s| !s.is_empty()) {
            args.extend(["-P".into(), r]);
        }
        let mut option = |s: String| args.extend(["-o".into(), s]);
        if self.paper != 0 {
            option(format!("media={}", MEDIA[self.paper].0));
        }
        if self.orientation != 0 {
            option(format!("orientation-requested={}", self.orientation + 2));
        }
        if self.sides != 0 {
            option(format!(
                "sides={}",
                [
                    "",
                    "one-sided",
                    "two-sided-long-edge",
                    "two-sided-short-edge"
                ][self.sides]
            ));
        }
        if self.color != 0 {
            option(format!(
                "print-color-mode={}",
                ["", "color", "monochrome"][self.color]
            ));
        }
        if self.per_sheet != 0 {
            option(format!("number-up={}", LAYOUT[self.per_sheet]));
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_imposition_is_applied_once() {
        let o = Options {
            copies: 3,
            paper: 1,
            orientation: 2,
            scale: 2,
            per_sheet: 3,
            color: 2,
            sides: 2,
            pages: "2, 4–6".into(),
        };
        let layout = o.native().unwrap();
        assert_eq!(layout.pages, [(2, 2), (4, 6)]);
        assert_eq!((layout.scale, layout.per_sheet), (90, 4));
        assert!(layout.landscape && layout.monochrome);
        assert_eq!(
            o.composed().lp_args(),
            [
                "-n",
                "3",
                "-o",
                "media=A4",
                "-o",
                "sides=two-sided-long-edge",
                "-o",
                "print-color-mode=monochrome"
            ]
        );
    }
    #[test]
    fn validate_ranges() {
        let mut o = Options {
            pages: "1, 3-5, 7".into(),
            ..Default::default()
        };
        assert_eq!(o.ranges(true).as_deref(), Some("0,2-4,6"));
        assert_eq!(o.ranges(false).as_deref(), Some("1,3-5,7"));
        for bad in ["0", "3-1", "2,2", "1-", "1,-o", "2,1", "9999999", "1,,2"] {
            o.pages = bad.into();
            assert!(o.ranges(true).is_none());
        }
    }
    #[test]
    fn separate_lp_arguments() {
        let o = Options {
            pages: "2-4".into(),
            copies: 3,
            sides: 2,
            color: 2,
            per_sheet: 2,
            orientation: 2,
            paper: 1,
            ..Default::default()
        };
        assert_eq!(
            o.lp_args(),
            [
                "-n",
                "3",
                "-P",
                "2-4",
                "-o",
                "media=A4",
                "-o",
                "orientation-requested=4",
                "-o",
                "sides=two-sided-long-edge",
                "-o",
                "print-color-mode=monochrome",
                "-o",
                "number-up=2"
            ]
        );
    }
}
