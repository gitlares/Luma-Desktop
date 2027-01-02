//! A single-line editor for renaming, searching and Go to Folder.
//! Input methods and dead-key composition wait for the shared luma-ui field.
use gpui::{ClipboardItem, Keystroke};

#[derive(Default, Clone)]
pub struct Field {
    pub text: String,
    /// Byte offsets on character boundaries. Equal when nothing is selected.
    pub caret: usize,
    pub anchor: usize,
}

impl Field {
    /// Select the name without its extension, ready to type over it.
    pub fn naming(text: String, folder: bool) -> Self {
        let end = match text.rfind('.') {
            Some(dot) if dot > 0 && !folder => dot,
            _ => text.len(),
        };
        Self {
            text,
            anchor: 0,
            caret: end,
        }
    }
    pub fn parts(&self) -> (&str, &str, &str) {
        let (a, b) = self.range();
        (&self.text[..a], &self.text[a..b], &self.text[b..])
    }
    fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    fn insert(&mut self, text: &str) {
        let (a, b) = self.range();
        self.text.replace_range(a..b, text);
        self.caret = a + text.len();
        self.anchor = self.caret;
    }
    fn go(&mut self, to: usize, extend: bool) {
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
    }
    fn before(&self, i: usize) -> usize {
        self.text[..i]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn after(&self, i: usize) -> usize {
        self.text[i..]
            .chars()
            .next()
            .map_or(i, |c| i + c.len_utf8())
    }
    /// Edit for a key. Returns true when the key was used.
    pub fn key(&mut self, k: &Keystroke, cx: &mut gpui::App) -> bool {
        let m = k.modifiers;
        let (a, b) = self.range();
        match k.key.as_str() {
            "a" if m.platform => {
                self.anchor = 0;
                self.caret = self.text.len();
            }
            "c" | "x" if m.platform => {
                if a != b {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.text[a..b].into()));
                    if k.key == "x" {
                        self.insert("");
                    }
                }
            }
            "v" if m.platform => {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.insert(&text.replace(['\n', '\r'], " "));
                }
            }
            "left" if m.platform => self.go(0, m.shift),
            "right" if m.platform => self.go(self.text.len(), m.shift),
            "up" | "home" => self.go(0, m.shift),
            "down" | "end" => self.go(self.text.len(), m.shift),
            "left" if a != b && !m.shift => self.go(a, false),
            "right" if a != b && !m.shift => self.go(b, false),
            "left" => self.go(self.before(self.caret), m.shift),
            "right" => self.go(self.after(self.caret), m.shift),
            "backspace" => {
                if a == b {
                    self.anchor = if m.platform { 0 } else { self.before(a) };
                }
                self.insert("");
            }
            "delete" => {
                if a == b {
                    self.anchor = self.after(a);
                }
                self.insert("");
            }
            _ => match &k.key_char {
                Some(text) if !m.platform && !m.control && !text.chars().any(char::is_control) => {
                    self.insert(text)
                }
                _ => return false,
            },
        }
        true
    }
}

#[test]
fn naming_keeps_the_extension() {
    let field = Field::naming("año.tar".into(), false);
    assert_eq!(field.parts(), ("", "año", ".tar"));
    assert_eq!(Field::naming(".config".into(), false).parts().1, ".config");
}
