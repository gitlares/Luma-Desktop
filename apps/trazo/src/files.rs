//! Lossless UTF-8 and a deliberately small, strict RTF subset.
use gpdoc::Document;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

const MAX: usize = 2 * 1024 * 1024;
const STYLES: [(&str, &str); 3] = [("bold", "b"), ("italic", "i"), ("underline", "ul")];
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Problem {
    Unsupported,
    Conflict,
    Io,
    TooLarge,
    Styled,
    Pdf,
    Printing,
}
impl From<std::io::Error> for Problem {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}
type Result<T> = std::result::Result<T, Problem>;

#[derive(Default, Clone)]
pub struct File {
    pub path: Option<PathBuf>,
    original: Vec<u8>,
    crlf: bool,
    bom: bool,
    pub imported: bool,
}

pub(super) fn rich(path: &Path) -> Result<bool> {
    match path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "txt" => Ok(false),
        "rtf" => Ok(true),
        _ => Err(Problem::Unsupported),
    }
}
fn read(path: &Path) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(path)?;
    if !m.is_file() {
        return Err(Problem::Unsupported);
    }
    if m.len() > MAX as u64 {
        return Err(Problem::TooLarge);
    }
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(MAX as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > MAX {
        return Err(Problem::TooLarge);
    }
    Ok(data)
}

impl File {
    pub fn open(path: PathBuf) -> Result<(Self, String)> {
        let path = fs::canonicalize(path)?;
        let rtf = rich(&path)?;
        let original = read(&path)?;
        let text = std::str::from_utf8(&original).map_err(|_| Problem::Unsupported)?;
        if text.contains('\0') {
            return Err(Problem::Unsupported);
        }
        let bom = text.starts_with('\u{feff}');
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let crlf = !rtf && text.contains("\r\n");
        let imported = rtf && text.starts_with(r"{\rtf1\ansi\ansicpg1252\cocoartf");
        let data = if rtf {
            parse_rtf(text)?
        } else {
            let clean = text.replace("\r\n", "\n");
            if clean.contains('\r')
                || (crlf && text.matches('\n').count() != text.matches("\r\n").count())
            {
                return Err(Problem::Unsupported);
            }
            if clean.matches('\n').count() > 50000 {
                return Err(Problem::TooLarge);
            }
            let blocks: Vec<_> = clean
                .split('\n')
                .map(|line| {
                    paragraph(if line.is_empty() {
                        vec![]
                    } else {
                        vec![json!({"type":"text","text":line})]
                    })
                })
                .collect();
            json!({"type":"doc","content":blocks}).to_string()
        };
        Ok((
            Self {
                path: Some(path),
                original,
                crlf,
                bom,
                imported,
            },
            data,
        ))
    }
    pub fn save(&mut self, path: PathBuf, doc: &Document) -> Result<()> {
        let is_rich = rich(&path)?;
        let mut data = if is_rich {
            encode_rtf(doc)?
        } else {
            let mut lines = vec![];
            for b in doc.blocks() {
                if (0..b.child_count()).any(|i| !b.child(i).marks().is_empty()) {
                    return Err(Problem::Styled);
                }
                lines.push(b.text_content());
            }
            lines.join(if self.crlf { "\r\n" } else { "\n" })
        };
        if self.bom && !is_rich {
            data.insert(0, '\u{feff}')
        }
        if data.len() > MAX {
            return Err(Problem::TooLarge);
        }
        let same = self.path.as_ref() == Some(&path);
        if same && self.imported {
            return Err(Problem::Conflict);
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let temp = path.with_file_name(format!(
            ".luma-trazo-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let mut out = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)?;
        let result = (|| -> Result<()> {
            out.write_all(data.as_bytes())?;
            if same {
                let meta = fs::symlink_metadata(&path)?;
                if !meta.is_file()
                    || meta.nlink() != 1
                    || meta.permissions().readonly()
                    || read(&path)? != self.original
                {
                    return Err(Problem::Conflict);
                }
                out.set_permissions(meta.permissions())?;
                out.sync_all()?;
                fs::rename(&temp, &path)?;
            } else {
                out.sync_all()?;
                fs::hard_link(&temp, &path).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        Problem::Conflict
                    } else {
                        Problem::Io
                    }
                })?;
            }
            Ok(())
        })();
        let _ = fs::remove_file(&temp);
        result?;
        self.imported = false;
        self.path = Some(path);
        self.original = data.into_bytes();
        Ok(())
    }
}

fn paragraph(runs: Vec<Value>) -> Value {
    json!({"type":"paragraph","content":runs})
}

pub(super) fn pdf_content(doc: &Document) -> Result<Vec<luma_pdf::export::Paragraph>> {
    doc.blocks()
        .iter()
        .map(|b| {
            (0..b.child_count())
                .map(|i| {
                    let node = b.child(i);
                    let mut run = luma_pdf::export::Run {
                        text: node.projected_text().to_string(),
                        ..Default::default()
                    };
                    for mark in node.marks() {
                        match mark.kind.as_ref() {
                            "bold" => run.bold = true,
                            "italic" => run.italic = true,
                            "underline" => run.underline = true,
                            _ => return Err(Problem::Pdf),
                        }
                    }
                    Ok(run)
                })
                .collect()
        })
        .collect()
}

pub(super) fn export_pdf(path: &Path, doc: &Document) -> Result<()> {
    use std::io::ErrorKind;
    luma_pdf::export::create(path, &pdf_content(doc)?).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => Problem::Conflict,
        ErrorKind::FileTooLarge => Problem::TooLarge,
        ErrorKind::Unsupported | ErrorKind::InvalidInput | ErrorKind::InvalidData => Problem::Pdf,
        _ => Problem::Io,
    })
}

fn encode_rtf(doc: &Document) -> Result<String> {
    use std::fmt::Write;
    let mut out = String::from(r"{\rtf1\ansi\uc1 ");
    for (index, block) in doc.blocks().iter().enumerate() {
        if index > 0 {
            out.push_str("\\par\n")
        }
        for i in 0..block.child_count() {
            let run = block.child(i);
            out.push('{');
            for mark in run.marks() {
                let (_, word) = STYLES
                    .iter()
                    .find(|(name, _)| *name == mark.kind)
                    .ok_or(Problem::Unsupported)?;
                write!(out, "\\{word} ").unwrap();
            }
            for unit in run.projected_text().encode_utf16() {
                match unit {
                    9 => out.push_str("\\tab "),
                    92 | 123 | 125 => {
                        out.push('\\');
                        out.push(unit as u8 as char)
                    }
                    32..=126 => out.push(unit as u8 as char),
                    _ => write!(out, "\\u{}?", unit as i16).unwrap(),
                }
                if out.len() > MAX {
                    return Err(Problem::TooLarge);
                }
            }
            out.push('}');
        }
    }
    out.push('}');
    Ok(out)
}

// Reject unknown control words and destinations instead of flattening another editor's file.
fn parse_rtf(text: &str) -> Result<String> {
    let mut src = text
        .trim_end()
        .strip_prefix(r"{\rtf1")
        .and_then(|t| t.strip_suffix('}'))
        .ok_or(Problem::Unsupported)?;
    if !src.is_ascii() {
        return Err(Problem::Unsupported);
    }
    let cocoa = src.starts_with(r"\ansi\ansicpg1252\cocoartf");
    let mut fallback = true;
    let mut blocks = Vec::new();
    let mut runs = Vec::new();
    let mut units = Vec::<u16>::new();
    let mut stack = Vec::new();
    let mut flags = [false; 3];
    let flush = |runs: &mut Vec<Value>, units: &mut Vec<u16>, flags: [bool; 3]| -> Result<()> {
        if units.is_empty() {
            return Ok(());
        }
        let text = String::from_utf16(units).map_err(|_| Problem::Unsupported)?;
        units.clear();
        let marks: Vec<_> = STYLES
            .iter()
            .zip(flags)
            .filter(|(_, on)| *on)
            .map(|((name, _), _)| json!({"type":name}))
            .collect();
        runs.push(json!({"type":"text","text":text,"marks":marks}));
        Ok(())
    };
    let mut controls = 0;
    while !src.is_empty() {
        // Cocoa metadata and font tables are excluded from the editable copy.
        if cocoa
            && [r"{\fonttbl", r"{\colortbl", r"{\*\expandedcolortbl"]
                .iter()
                .any(|prefix| src.starts_with(prefix))
        {
            let mut depth = 0;
            let mut end = None;
            for (i, b) in src.bytes().enumerate() {
                match b {
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(i + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            src = &src[end.ok_or(Problem::Unsupported)?..];
            continue;
        }
        let c = src.as_bytes()[0];
        src = &src[1..];
        if matches!(c, b'{' | b'}' | b'\\') {
            controls += 1;
            if controls > 150000 {
                return Err(Problem::TooLarge);
            }
        }
        match c {
            b'\r' | b'\n' => {}
            b'{' | b'}' => {
                flush(&mut runs, &mut units, flags)?;
                if c == b'{' {
                    if stack.len() >= 32 {
                        return Err(Problem::Unsupported);
                    }
                    stack.push((flags, fallback))
                } else {
                    (flags, fallback) = stack.pop().ok_or(Problem::Unsupported)?
                }
            }
            b'\\' => {
                if src.starts_with(['\\', '{', '}']) {
                    units.push(src.as_bytes()[0] as u16);
                    src = &src[1..];
                    continue;
                }
                if cocoa && src.starts_with('\'') {
                    let hex = src.get(1..3).ok_or(Problem::Unsupported)?;
                    let ch = u8::from_str_radix(hex, 16).map_err(|_| Problem::Unsupported)?;
                    let code = if (128..160).contains(&ch) {
                        "€�‚ƒ„…†‡ˆ‰Š‹Œ�Ž��‘’“”•–—˜™š›œ�žŸ"
                            .chars()
                            .nth((ch - 128) as usize)
                            .ok_or(Problem::Unsupported)? as u16
                    } else {
                        ch as u16
                    };
                    if code == 0xfffd {
                        return Err(Problem::Unsupported);
                    }
                    units.push(code);
                    src = &src[3..];
                    continue;
                }
                if cocoa && src.starts_with('\n') {
                    src = &src[1..];
                    flush(&mut runs, &mut units, flags)?;
                    blocks.push(paragraph(std::mem::take(&mut runs)));
                    continue;
                }
                let n = src.bytes().take_while(u8::is_ascii_alphabetic).count();
                let word = &src[..n];
                src = &src[n..];
                let n = src
                    .bytes()
                    .take_while(|b| b.is_ascii_digit() || *b == b'-')
                    .count();
                let arg = &src[..n];
                src = &src[n..];
                src = src.strip_prefix(' ').unwrap_or(src);
                match (word, arg) {
                    ("u", _) => {
                        let code = arg.parse::<i32>().map_err(|_| Problem::Unsupported)?;
                        if !(-32768..=65535).contains(&code) {
                            return Err(Problem::Unsupported);
                        }
                        if fallback {
                            src = src.strip_prefix('?').ok_or(Problem::Unsupported)?;
                        }
                        units.push(code as u16)
                    }
                    ("tab", "") => units.push(9),
                    ("uc", "0") if cocoa => fallback = false,
                    ("uc", "1") => fallback = true,
                    ("ansi", "") | ("pard", "") => {}
                    ("ansicpg", "1252")
                    | (
                        "cocoartf" | "cocoatextscaling" | "cocoaplatform" | "tx" | "pardirnatural"
                        | "partightenfactor" | "f" | "fs" | "cf",
                        _,
                    ) if cocoa => {}
                    _ => {
                        flush(&mut runs, &mut units, flags)?;
                        match (word, arg) {
                            ("par", "") => blocks.push(paragraph(std::mem::take(&mut runs))),
                            ("plain", "") => flags = [false; 3],
                            ("ulnone", "") => flags[2] = false,
                            (_, "" | "0" | "1") => {
                                let pos = STYLES
                                    .iter()
                                    .position(|(_, w)| word == *w)
                                    .ok_or(Problem::Unsupported)?;
                                flags[pos] = arg != "0"
                            }
                            _ => return Err(Problem::Unsupported),
                        }
                    }
                }
            }
            32..=126 => units.push(c as u16),
            _ => return Err(Problem::Unsupported),
        }
    }
    if !stack.is_empty() {
        return Err(Problem::Unsupported);
    }
    flush(&mut runs, &mut units, flags)?;
    blocks.push(paragraph(runs));
    Ok(json!({"type":"doc","content":blocks}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpdoc::Editor;
    fn decode(src: &str) -> Editor {
        Editor::from_json(&crate::config(), &parse_rtf(src).unwrap()).unwrap()
    }
    #[test]
    fn styled_unicode_round_trip() {
        let original = decode(
            r"{\rtf1\ansi\uc1 {\b Hola {\i\ul Luma}} \{\\\}\tab \u-10179?\u-8704?\par \par fin}",
        );
        let exported = encode_rtf(original.document()).unwrap();
        let reopened = decode(&exported);
        let b = reopened.document().blocks();
        assert_eq!(b.len(), 3);
        assert_eq!(b[0].text_content(), "Hola Luma {\\}\t😀");
        assert_eq!(b[0].child(1).marks().len(), 3);
        assert_eq!(b[1].text_content(), "");
        assert_eq!(original.document().root(), reopened.document().root());
    }
    #[test]
    fn pdf_snapshot_preserves_styles_and_source() {
        let editor = decode(r"{\rtf1\ansi Hola {\b\i\ul Luma}\par \par fin}");
        let before = editor.document().root().clone();
        let snapshot = pdf_content(editor.document()).unwrap();
        assert_eq!(snapshot.len(), 3);
        let run = &snapshot[0][1];
        assert_eq!(run.text, "Luma");
        assert!(run.bold && run.italic && run.underline);
        assert_eq!(editor.document().root(), &before);
    }
    #[test]
    fn unknown_or_broken_rtf_is_rejected() {
        for src in [
            r"{\rtf1\pict image}",
            r"{\rtf1{\b nested}",
            r"{\rtf1\u-10179?}",
            r"{\rtf1\object foo}",
            r"{\rtf1\fs45 Hello}",
        ] {
            assert!(parse_rtf(src).is_err(), "{src}")
        }
    }
    #[test]
    fn mac_copy() {
        let s = include_str!("../tests/cocoa.rtf");
        let editor = decode(s);
        assert_eq!(
            editor.document().blocks()[1].text_content(),
            "Prueba de edición 😀"
        );
        let (mut file, _) =
            File::open(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/cocoa.rtf")).unwrap();
        assert!(file.imported);
        assert_eq!(
            file.save(file.path.clone().unwrap(), editor.document()),
            Err(Problem::Conflict)
        );
    }
    #[test]
    fn plain_text_preserves_bytes_and_prevents_loss() {
        let dir = std::env::temp_dir().join(format!("trazo-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("a.txt");
        let data = "\u{feff}¡Hola!\r\n\r\n**Trázo**\r\n";
        fs::write(&path, data).unwrap();
        let (mut file, src) = File::open(path.clone()).unwrap();
        let editor = Editor::from_json(&crate::config(), &src).unwrap();
        file.save(path.clone(), editor.document()).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), data);
        let styled = decode(r"{\rtf1\b Hola}");
        assert_eq!(
            file.save(path.clone(), styled.document()),
            Err(Problem::Styled)
        );
        fs::write(&path, "out of band").unwrap();
        assert_eq!(
            file.save(path.clone(), editor.document()),
            Err(Problem::Conflict)
        );
        assert_eq!(
            File::default().save(path.clone(), editor.document()),
            Err(Problem::Conflict)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "out of band");
        let alias = dir.join("alias.txt");
        std::os::unix::fs::symlink(&path, &alias).unwrap();
        assert_eq!(File::open(alias).unwrap().0.path, Some(path.clone()));
        fs::remove_file(&path).unwrap();
        assert!(file.save(path.clone(), editor.document()).is_err());
        assert!(!path.exists());
        assert!(File::open(path).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn literals_undo_and_redo() {
        let mut e = Editor::from_config(&crate::config()).unwrap();
        e.paste_text("**hello** _world_").unwrap();
        assert_eq!(e.document().blocks()[0].text_content(), "**hello** _world_");
        e.undo().unwrap();
        assert_eq!(e.document().blocks()[0].text_content(), "");
        e.redo().unwrap();
        assert_eq!(e.document().blocks()[0].text_content(), "**hello** _world_");
    }
    #[test]
    fn english_spanish_and_fallback() {
        assert_eq!(crate::labels("es_MX.UTF-8").save, "Guardar");
        assert_eq!(crate::labels("en_US").save, "Save");
        assert_eq!(crate::labels("fr").save, "Save");
    }
}
