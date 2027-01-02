//! New documents only. Layout dimensions are in points.
use crate::print::Layout;
use krilla::{
    Document,
    geom::{PathBuilder, Point, Rect},
    page::PageSettings,
    text::{Font, TextDirection},
};
use std::{
    fs,
    io::{self, ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default, Debug, Clone)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}
pub type Paragraph = Vec<Run>;

const SIZE: f32 = 12.;
#[cfg(test)]
const WIDTH: f32 = 504.;
const LINES: usize = 40;
const FONTS: [&str; 4] = [
    "DejaVuSans.ttf",
    "DejaVuSans-Bold.ttf",
    "DejaVuSans-Oblique.ttf",
    "DejaVuSans-BoldOblique.ttf",
];

fn measure(face: &rustybuzz::Face, text: &str) -> io::Result<f32> {
    let mut input = rustybuzz::UnicodeBuffer::new();
    input.push_str(text);
    input.guess_segment_properties();
    let glyphs = rustybuzz::shape(face, &[], input);
    if glyphs.glyph_infos().iter().any(|g| g.glyph_id == 0) {
        return Err(ErrorKind::Unsupported.into());
    }
    Ok(glyphs
        .glyph_positions()
        .iter()
        .map(|p| p.x_advance as f32)
        .sum::<f32>()
        * SIZE
        / face.units_per_em() as f32)
}

struct Span<'a> {
    x: f32,
    width: f32,
    text: &'a str,
    font: usize,
    underline: bool,
}

fn layout<'a>(
    paragraphs: &'a [Paragraph],
    faces: &[Option<rustybuzz::Face>],
    max_width: f32,
) -> io::Result<Vec<Vec<Span<'a>>>> {
    let mut lines = Vec::new();
    for paragraph in paragraphs {
        let mut line: Vec<Span<'_>> = Vec::new();
        let mut x = 0.0_f32;
        for run in paragraph {
            let font = run.bold as usize + 2 * run.italic as usize;
            let face = faces[font].as_ref().ok_or(ErrorKind::Unsupported)?;
            let mut start = 0;
            let mut offset = 0;
            for token in run.text.split_word_bounds() {
                match token {
                    "\t" => {
                        offset += token.len();
                        start = offset;
                        x = ((x / 36.0_f32).floor() + 1.) * 36.;
                        continue;
                    }
                    "\r" | "\n" | "\r\n" => {
                        offset += token.len();
                        start = offset;
                        lines.push(std::mem::take(&mut line));
                        x = 0.;
                        continue;
                    }
                    _ => (),
                }
                // Split oversized words only at grapheme boundaries. Keep shaping
                // work bounded even when an input has no word breaks.
                let mut rest = token;
                while !rest.is_empty() {
                    let mut end = rest
                        .grapheme_indices(true)
                        .nth(128)
                        .map_or(rest.len(), |(i, _)| i);
                    let mut width = measure(face, &rest[..end])?;
                    while width > max_width {
                        let next = rest[..end]
                            .grapheme_indices(true)
                            .map(|(i, _)| i)
                            .take_while(|i| *i <= end / 2)
                            .last()
                            .unwrap_or(0);
                        if next == 0 {
                            return Err(ErrorKind::Unsupported.into());
                        }
                        end = next;
                        width = measure(face, &rest[..end])?;
                    }
                    if x + width > max_width {
                        lines.push(std::mem::take(&mut line));
                        x = 0.;
                    }
                    // Keep contiguous pieces of a styled line in one PDF text run.
                    if offset > start && !line.is_empty() {
                        let last = line.last_mut().unwrap();
                        last.text = &run.text[start..offset + end];
                        last.width += width;
                    } else {
                        start = offset;
                        line.push(Span {
                            x,
                            width,
                            text: &rest[..end],
                            font,
                            underline: run.underline,
                        });
                    }
                    offset += end;
                    x += width;
                    rest = &rest[end..];
                }
            }
        }
        lines.push(line);
        if lines.len() > LINES * 2000 {
            return Err(ErrorKind::FileTooLarge.into());
        }
    }
    if lines.is_empty() {
        lines.push(Vec::new())
    }
    Ok(lines)
}

/// Compose selectable text and vector underlines without a graphical session.
pub fn compose(paragraphs: &[Paragraph]) -> io::Result<Vec<u8>> {
    compose_print(paragraphs, &Layout::default())
}

/// Reflow a new text document, select logical pages, then impose on sheets.
/// Current text and vector decorations are black in both color modes.
pub fn compose_print(paragraphs: &[Paragraph], settings: &Layout) -> io::Result<Vec<u8>> {
    settings.validate()?;
    let (width, height) = settings.points();
    let zoom = settings.scale as f32 / 100.;
    let rows = ((height - 108.) / (17. * zoom)).floor() as usize;
    let mut needed = [false; 4];
    let mut bytes = 0usize;
    for r in paragraphs.iter().flatten() {
        needed[r.bold as usize + 2 * r.italic as usize] = true;
        bytes = bytes.saturating_add(r.text.len());
    }
    if bytes > 2 * 1024 * 1024 || paragraphs.len() > LINES * 2000 {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let mut data = Vec::new();
    let mut fonts = Vec::new();
    for (name, used) in FONTS.into_iter().zip(needed) {
        if used {
            let file = fs::read(Path::new("/usr/share/fonts/truetype/dejavu").join(name))?;
            fonts.push(Some(
                Font::new(file.clone().into(), 0).ok_or(ErrorKind::InvalidData)?,
            ));
            data.push(file);
        } else {
            fonts.push(None);
            data.push(Vec::new());
        }
    }
    let faces: Vec<_> = data
        .iter()
        .map(|d| rustybuzz::Face::from_slice(d, 0))
        .collect();
    let lines = layout(paragraphs, &faces, (width - 108.) / zoom)?;
    let count = lines.len().div_ceil(rows);
    if count > 2000 {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let mut pages = Vec::new();
    if settings.pages.is_empty() {
        pages.extend(0..count);
    }
    for &(a, b) in &settings.pages {
        if b as usize > count {
            return Err(ErrorKind::InvalidInput.into());
        }
        pages.extend((a as usize - 1)..b as usize);
    }
    let (cols, down) = match (settings.per_sheet, settings.landscape) {
        (2, false) => (1, 2),
        (2, true) => (2, 1),
        (4, _) => (2, 2),
        (6, false) => (2, 3),
        (6, true) => (3, 2),
        _ => (1, 1),
    };
    let cell_w = width / cols as f32;
    let cell_h = height / down as f32;
    let fit = (cell_w / width).min(cell_h / height);
    let factor = fit * zoom;
    let mut doc = Document::new();
    for sheet in pages.chunks(settings.per_sheet as usize) {
        let mut page = doc.start_page_with(PageSettings::from_wh(width, height).unwrap());
        let mut surface = page.surface();
        for (slot, &logical) in sheet.iter().enumerate() {
            let left = (slot % cols) as f32 * cell_w + (cell_w - fit * width) * 0.5 + 54. * fit;
            let top = (slot / cols) as f32 * cell_h + (cell_h - fit * height) * 0.5 + 54. * fit;
            for (i, line) in lines[logical * rows..].iter().take(rows).enumerate() {
                let y = top + factor * (12. + i as f32 * 17.);
                for span in line {
                    let x = left + factor * span.x;
                    surface.draw_text(
                        Point::from_xy(x, y),
                        fonts[span.font].as_ref().unwrap().clone(),
                        SIZE * factor,
                        span.text,
                        false,
                        TextDirection::Auto,
                    );
                    if span.underline && span.width > 0. {
                        let mut path = PathBuilder::new();
                        path.push_rect(
                            Rect::from_xywh(
                                x,
                                y + 1.5 * factor,
                                span.width * factor,
                                0.65 * factor,
                            )
                            .ok_or(ErrorKind::InvalidData)?,
                        );
                        surface.draw_path(&path.finish().ok_or(ErrorKind::InvalidData)?);
                    }
                }
            }
        }
        surface.finish();
        page.finish();
    }
    doc.finish().map_err(|_| ErrorKind::InvalidData.into())
}

/// Publish a complete, private file without overwriting any destination.
pub fn create(path: &Path, paragraphs: &[Paragraph]) -> io::Result<()> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
    {
        return Err(ErrorKind::InvalidInput.into());
    }
    if path.try_exists()? {
        return Err(ErrorKind::AlreadyExists.into());
    }
    let bytes = compose(paragraphs)?;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = path.with_file_name(format!(
        ".luma-pdf-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = file
        .write_all(&bytes)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::hard_link(&temp, path));
    let _ = fs::remove_file(temp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reflow_precedes_ranges_and_imposition() {
        let paragraphs = vec![vec![]; 80];
        let mut options = Layout {
            pages: vec![(3, 3)],
            ..Layout::default()
        };
        assert_eq!(
            compose_print(&paragraphs, &options).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
        options.landscape = true;
        let pdf = compose_print(&paragraphs, &options).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("792 612"));
        options.landscape = false;
        options.scale = 125;
        assert!(compose_print(&paragraphs, &options).is_ok());
        options.scale = 75;
        assert!(compose_print(&paragraphs, &options).is_err());
        options.pages.clear();
        options.per_sheet = 2;
        let pdf = compose_print(&paragraphs, &options).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("/Count 1"));
    }

    #[test]
    fn publish_once() {
        let path = std::env::temp_dir().join(format!("luma-test-{}.pdf", std::process::id()));
        let run = Run {
            text: "Edición\tInformación € ".repeat(12),
            bold: true,
            underline: true,
            ..Default::default()
        };
        create(&path, &[vec![run]]).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(
            create(&path, &[]).unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&path).unwrap(), bytes);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn styled_runs_tabs_and_breaks() {
        let data = fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").unwrap();
        let faces = [rustybuzz::Face::from_slice(&data, 0)];
        let run = |s: &str| Run {
            text: s.into(),
            ..Default::default()
        };
        let doc = vec![vec![run("One two"), run(" three\tfour\nfive")]];
        let lines = layout(&doc, &faces, WIDTH).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[0].iter().map(|s| s.text).collect::<Vec<_>>(),
            ["One two", " three", "four"]
        );
        assert_eq!(lines[1][0].text, "five");
    }
    #[test]
    fn wrap_and_paginate() {
        let data = fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").unwrap();
        let faces = [rustybuzz::Face::from_slice(&data, 0)];
        let mut doc = vec![vec![]; LINES];
        doc.push(vec![Run {
            text: "a".repeat(600),
            ..Default::default()
        }]);
        let lines = layout(&doc, &faces, WIDTH).unwrap();
        assert!(lines.len() > LINES + 1);
        assert!(lines.iter().flatten().all(|s| s.x + s.width <= WIDTH));
        assert_eq!(
            lines.iter().flatten().map(|s| s.text.len()).sum::<usize>(),
            600
        );
    }
}
