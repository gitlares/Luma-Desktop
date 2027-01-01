#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mode {
    pub glass: bool,
    pub shadows: bool,
}

impl Mode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "off" | "shadows" | "glass" | "both" => Some(Self {
                glass: matches!(value, "glass" | "both"),
                shadows: matches!(value, "shadows" | "both"),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_are_independent() {
        for (name, glass, shadows) in [
            ("off", false, false),
            ("glass", true, false),
            ("shadows", false, true),
            ("both", true, true),
        ] {
            assert_eq!(Mode::parse(name), Some(Mode { glass, shadows }));
        }
        assert_eq!(Mode::parse("unknown"), None);
    }
}
