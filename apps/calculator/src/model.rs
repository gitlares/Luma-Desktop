//! Fixed-point decimal arithmetic, with twelve places and a bounded expression.
const ONE: i128 = 1_000_000_000_000;
const LIMIT: i128 = ONE * ONE;
const MAX_OPS: usize = 32;

fn parse(s: &str) -> Option<i128> {
    let raw = s.strip_prefix('-').unwrap_or(s);
    let (whole, part) = raw.split_once('.').unwrap_or((raw, ""));
    if raw == "."
        || raw.is_empty()
        || whole.len() > 12
        || part.len() > 12
        || !whole
            .bytes()
            .chain(part.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let n = whole.parse::<i128>().unwrap_or(0) * ONE
        + part.parse::<i128>().unwrap_or(0) * 10_i128.pow(12 - part.len() as u32);
    Some(if s.starts_with('-') { -n } else { n })
}

fn number(n: i128) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let n = n.abs();
    let mut text = format!("{sign}{}", n / ONE);
    if n % ONE != 0 {
        text.push_str(format!(".{:012}", n % ONE).trim_end_matches('0'));
    }
    text
}

fn ratio(n: i128, d: i128) -> Option<i128> {
    if d == 0 {
        return None;
    }
    let sign = n.signum() * d.signum();
    Some(sign * ((n.abs() + d.abs() / 2) / d.abs()))
}

fn apply(a: i128, op: char, b: i128) -> Option<i128> {
    // Split the product to keep the intermediate below 10^36.
    let v = match op {
        '+' => a + b,
        '-' => a - b,
        '*' => (a / ONE) * b + ratio((a % ONE) * b, ONE)?,
        '/' => ratio(a * ONE, b)?,
        _ => return None,
    };
    (v.abs() < LIMIT).then_some(v)
}

fn glyph(op: char) -> char {
    match op {
        '*' => '×',
        '/' => '÷',
        '-' => '−',
        other => other,
    }
}
fn priority(op: char) -> u8 {
    match op {
        '*' | '/' => 2,
        '+' | '-' => 1,
        _ => 0,
    }
}

#[derive(Default)]
pub struct Calculator {
    pub entry: String,
    pub error: bool,
    pending: Vec<(i128, char)>,
    history: String,
    repeat: Option<(char, i128)>,
    finished: bool,
}
impl Calculator {
    pub fn display(&self) -> String {
        if !self.entry.is_empty() {
            self.entry.clone()
        } else if let Some((n, _)) = self.pending.last() {
            number(*n)
        } else {
            "0".into()
        }
    }
    pub fn expression(&self) -> String {
        if self.finished {
            return self.history.clone();
        }
        self.pending
            .iter()
            .map(|(n, op)| format!("{} {} ", number(*n), glyph(*op)))
            .collect()
    }
    pub fn pending_op(&self) -> Option<char> {
        self.pending.last().map(|p| p.1)
    }
    fn reduce(&mut self, mut b: i128, op: char) -> Option<i128> {
        while let Some(&(a, last)) = self.pending.last() {
            if priority(last) < priority(op) {
                break;
            }
            self.pending.pop();
            b = apply(a, last, b)?;
        }
        Some(b)
    }
    pub fn paste(&mut self, text: &str) {
        if text.len() > 32 {
            return;
        }
        let raw = text.trim().replace('−', "-").replace(',', ".");
        if let Some(value) = parse(&raw) {
            if self.finished || self.error {
                *self = Self::default()
            }
            self.entry = number(value);
        }
    }
    pub fn key(&mut self, k: char) {
        if self.press(k).is_none() {
            *self = Self {
                error: true,
                ..Self::default()
            };
        }
    }
    fn press(&mut self, k: char) -> Option<()> {
        if k == 'a' || self.error || (self.finished && (k.is_ascii_digit() || k == '.' || k == 'b'))
        {
            *self = Self::default();
        }
        match k {
            'a' => {}
            'c' => {
                if self.entry.is_empty() || self.finished {
                    *self = Self::default()
                } else {
                    self.entry.clear();
                }
            }
            'b' => {
                if self.entry.is_empty() {
                    if let Some((n, _)) = self.pending.pop() {
                        self.entry = number(n)
                    }
                } else {
                    self.entry.pop();
                    if self.entry == "-" {
                        self.entry.clear()
                    }
                }
            }
            '0'..='9' | '.' => {
                let mut s = self.entry.clone();
                if k == '.' && s.is_empty() {
                    s.push('0')
                }
                if k != '.' && matches!(s.as_str(), "0" | "-0") {
                    s.pop();
                }
                s.push(k);
                if parse(&s).is_some() {
                    self.entry = s
                }
            }
            's' => {
                self.finished = false;
                self.repeat = None;
                if self.entry.starts_with('-') {
                    self.entry.remove(0);
                } else if self.entry.is_empty() {
                    self.entry = "-0".into();
                } else {
                    self.entry.insert(0, '-');
                }
            }
            '%' => {
                let n = parse(&self.display())?;
                let v = match self.pending.last() {
                    Some(&(a, '+' | '-')) => apply(a, '*', ratio(n, 100)?)?,
                    _ => ratio(n, 100)?,
                };
                self.entry = number(v);
                self.finished = false;
                self.repeat = None;
            }
            '+' | '-' | '*' | '/' => {
                if self.entry.is_empty()
                    && let Some(p) = self.pending.last_mut()
                {
                    p.1 = k;
                    return Some(());
                }
                if self.pending.len() >= MAX_OPS {
                    return Some(());
                }
                let value = self.reduce(parse(&self.display())?, k)?;
                self.pending.push((value, k));
                self.finished = false;
                self.repeat = None;
                self.entry.clear();
            }
            '=' => {
                let value = parse(&self.display())?;
                let result = if let Some((op, b)) = self.repeat.filter(|_| self.finished) {
                    self.history = format!("{} {} {} =", number(value), glyph(op), number(b));
                    apply(value, op, b)?
                } else {
                    self.history = format!("{}{} =", self.expression(), number(value));
                    self.repeat = self.pending_op().map(|op| (op, value));
                    self.reduce(value, '=')?
                };
                self.entry = number(result);
                self.finished = true;
            }
            _ => {}
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(s: &str) -> Calculator {
        let mut c = Calculator::default();
        for k in s.chars() {
            c.key(k)
        }
        c
    }
    #[test]
    fn calculations() {
        for (keys, expected) in [
            ("0.1+0.2=", "0.3"),
            ("2+3*4=", "14"),
            ("2+3==", "8"),
            ("12/4=", "3"),
            ("200+10%=", "220"),
            ("200-10%=", "180"),
            ("80*25%=", "20"),
            ("10s/4=", "-2.5"),
            ("4+7c3=", "7"),
            ("1/3=", "0.333333333333"),
            ("9*9=4", "4"),
            ("4+-2=", "2"),
            ("1..2", "1.2"),
            ("00023b", "2"),
            ("1/0=2+3=", "5"),
            ("999999999999*1=", "999999999999"),
            ("999999999999/999999999999=", "1"),
            ("1.5*1.5=", "2.25"),
        ] {
            let c = play(keys);
            assert!(!c.error, "{keys}");
            assert_eq!(c.display(), expected, "{keys}")
        }
    }
    #[test]
    fn invalid_operations() {
        for keys in ["2/0=", "999999999999+1=", "999999999999*999999999999="] {
            assert!(play(keys).error)
        }
    }
    #[test]
    fn paste_only_numbers() {
        let mut c = play("2+");
        c.paste("−1,5");
        c.key('=');
        assert_eq!(c.display(), "0.5");
        c.paste("1; exit");
        assert_eq!(c.display(), "0.5");
    }
}
