//! A single-line text field. Every value is wiped from memory when it is replaced or dropped.
use super::*;

/// PAM and polkit accept 512 bytes with the line end.
const LIMIT: usize = 500;

/// Text that may be a password. It never implements Debug or Display.
pub struct Secret(String);
impl Secret {
    fn new() -> Self {
        // Reserve once. Growing would leave copies behind.
        Self(String::with_capacity(LIMIT + 1))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        wipe(unsafe { self.0.as_mut_vec() });
    }
}
pub fn wipe(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.capacity(), 0);
    for b in bytes.iter_mut() {
        // SAFETY: a plain write through a valid reference that the compiler may not skip.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    bytes.clear();
}

pub struct Field {
    text: Secret,
    caret: usize,
    all: bool,
    secret: bool,
}
impl Field {
    pub fn new(secret: bool) -> Self {
        Self {
            text: Secret::new(),
            caret: 0,
            all: false,
            secret,
        }
    }
    pub fn with(value: &str) -> Self {
        let mut field = Self::new(false);
        field.insert(value);
        field
    }
    pub fn as_str(&self) -> &str {
        self.text.as_str()
    }
    pub fn is_empty(&self) -> bool {
        self.text.0.is_empty()
    }
    pub fn clear(&mut self) {
        *self = Self::new(self.secret);
    }
    pub fn take(&mut self) -> Secret {
        self.caret = 0;
        self.all = false;
        std::mem::replace(&mut self.text, Secret::new())
    }
    pub fn insert(&mut self, text: &str) {
        if self.all {
            self.clear();
        }
        let text = text.trim_end_matches(['\r', '\n']);
        if text.chars().any(char::is_control) || self.text.0.len() + text.len() > LIMIT {
            return;
        }
        self.text.0.insert_str(self.caret, text);
        self.caret += text.len();
    }
    fn before(&self) -> usize {
        self.text.0[..self.caret]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn after(&self) -> usize {
        self.text.0[self.caret..]
            .chars()
            .next()
            .map_or(self.caret, |c| self.caret + c.len_utf8())
    }
    fn remove(&mut self, from: usize, to: usize) {
        if self.all {
            self.clear();
            return;
        }
        // Shift in place, then clear the bytes past the new end.
        self.text.0.drain(from..to);
        self.caret = from;
        let bytes = unsafe { self.text.0.as_mut_vec() };
        let len = bytes.len();
        bytes.resize(bytes.capacity(), 0);
        bytes.truncate(len);
    }
    /// Returns whether the field used the key. Enter, Escape and Tab belong to the form.
    pub fn key(&mut self, k: &Keystroke, cx: &App) -> bool {
        let m = &k.modifiers;
        if m.platform {
            match k.key.as_str() {
                "a" => self.all = !self.is_empty(),
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        self.insert(&text)
                    }
                }
                "left" => self.move_to(0),
                "right" => self.move_to(self.text.0.len()),
                "backspace" => self.remove(0, self.caret),
                _ => return false,
            }
            return true;
        }
        match k.key.as_str() {
            "enter" | "escape" | "tab" => return false,
            "backspace" => self.remove(self.before(), self.caret),
            "delete" => {
                let (from, to) = (self.caret, self.after());
                self.remove(from, to)
            }
            "left" => self.move_to(if self.all { 0 } else { self.before() }),
            "right" => self.move_to(if self.all {
                self.text.0.len()
            } else {
                self.after()
            }),
            "home" | "up" => self.move_to(0),
            "end" | "down" => self.move_to(self.text.0.len()),
            _ if m.control => return false,
            "space" => self.insert(" "),
            _ => match &k.key_char {
                Some(text) => self.insert(text),
                None => return false,
            },
        }
        true
    }
    fn move_to(&mut self, at: usize) {
        self.caret = at;
        self.all = false;
    }
    /// The text with its caret. The placeholder shows while there is nothing else.
    pub fn view(&self, focused: bool, hint: &str, ink: Rgba, faint: Rgba) -> Div {
        let show = |s: &str| {
            if self.secret {
                "•".repeat(s.chars().count())
            } else {
                s.to_owned()
            }
        };
        let (left, right) = self.text.0.split_at(self.caret);
        let caret = div().flex_none().w(px(1.5)).h(px(16.)).bg(if focused && !self.all {
            ink
        } else {
            rgba(0)
        });
        let mut line = row().flex_1().min_w_0().overflow_hidden().text_color(ink);
        if self.is_empty() {
            return line.child(caret).child(
                div()
                    .truncate()
                    .text_color(faint)
                    .child(hint.to_owned()),
            );
        }
        if self.all && focused {
            line = line.child(
                div()
                    .bg(rgba(0x3a8cff66))
                    .rounded(px(3.))
                    .child(show(self.as_str())),
            );
            return line;
        }
        // Keep the caret in sight when the text is longer than the field.
        line.when(right.is_empty() && left.chars().count() > 22, |d| d.justify_end())
            .child(div().flex_none().child(show(left)))
            .child(caret)
            .child(div().flex_none().child(show(right)))
    }
}

#[::core::prelude::v1::test]
fn editing_and_wiping() {
    let mut f = Field::new(true);
    f.insert("añb\n");
    assert_eq!(f.as_str(), "añb");
    f.move_to(f.before());
    f.remove(f.before(), f.caret);
    assert_eq!((f.as_str(), f.caret), ("ab", 1));
    f.insert("🎵");
    assert_eq!(f.as_str(), "a🎵b");
    f.insert("two\nlines");
    f.insert(&"x".repeat(LIMIT));
    assert_eq!(f.as_str(), "a🎵b");
    f.all = true;
    f.insert("z");
    assert_eq!(f.take().as_str(), "z");
    assert!(f.is_empty());
    let mut bytes = b"secret".to_vec();
    wipe(&mut bytes);
    assert!(bytes.is_empty());
    // SAFETY: the allocation still holds its original six initialized bytes.
    unsafe { bytes.set_len(6) };
    assert_eq!(bytes, [0; 6]);
}
