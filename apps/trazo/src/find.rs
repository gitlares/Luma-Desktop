//! Literal, paragraph-local matches in GPDoc's UTF-16 coordinates.
use gpdoc::{DocPos, Document, Edit, Selection};
use std::ops::Range;

pub fn matches(doc: &Document, term: &str) -> Vec<Range<DocPos>> {
    if term.is_empty() {
        return vec![];
    }
    let mut hits = vec![];
    let width = term.encode_utf16().count();
    for (before, block) in doc.iter_blocks() {
        let text = block.text_content();
        let mut byte = 0;
        let mut pos = before.0 + 1;
        for (start, _) in text.match_indices(term) {
            pos += text[byte..start].encode_utf16().count();
            hits.push(DocPos(pos)..DocPos(pos + width));
            pos += width;
            byte = start + term.len();
        }
    }
    hits
}

pub fn index(hits: &[Range<DocPos>], selection: Range<DocPos>, previous: bool) -> usize {
    debug_assert!(!hits.is_empty());
    if previous {
        hits.iter()
            .rposition(|r| r.end <= selection.start)
            .unwrap_or(hits.len() - 1)
    } else {
        hits.iter()
            .position(|r| r.start >= selection.end)
            .unwrap_or(0)
    }
}

pub fn select(range: &Range<DocPos>) -> Selection {
    Selection::Text {
        anchor: range.start,
        head: range.end,
    }
}

// Use the first matched character's style, even at a boundary between runs.
pub fn replacement(doc: &Document, range: Range<DocPos>, text: &str) -> Result<Edit, gpdoc::Error> {
    let nodes = if text.is_empty() {
        vec![]
    } else {
        let (base, block) = doc.text_at(range.start)?;
        let mut offset = range.start.0 - base.0 - 1;
        let run = (0..block.child_count())
            .map(|i| block.child(i))
            .find(|r| {
                if offset < r.size() {
                    true
                } else {
                    offset -= r.size();
                    false
                }
            })
            .ok_or_else(|| gpdoc::Error::InvalidEdit("Missing text run".into()))?;
        vec![doc.schema().text(text, run.marks().to_vec())?]
    };
    Ok(Edit::ReplaceInline { range, nodes })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrap_and_unicode() {
        let mut e = gpdoc::Editor::from_config(&crate::config()).unwrap();
        e.paste_text("😀sol sol\nsol").unwrap();
        let hits = matches(e.document(), "sol");
        assert_eq!(
            hits,
            [
                DocPos(3)..DocPos(6),
                DocPos(7)..DocPos(10),
                DocPos(12)..DocPos(15)
            ]
        );
        assert_eq!(index(&hits, hits[0].clone(), true), 2);
        assert_eq!(index(&hits, hits[2].clone(), false), 0);
        assert!(matches(e.document(), "").is_empty());
    }
    #[test]
    fn styled_replacements_undo_as_one() {
        let mut e=gpdoc::Editor::from_json(&crate::config(),r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"a "},{"type":"text","text":"lu","marks":[{"type":"bold"}]},{"type":"text","text":"z luz"}]}]}"#).unwrap();
        let before = e.document().root().clone();
        let mut tx = e.transaction();
        for r in matches(e.document(), "luz").into_iter().rev() {
            tx.push(replacement(e.document(), r, "día").unwrap());
        }
        e.apply(tx).unwrap();
        let block = &e.document().blocks()[0];
        assert_eq!(block.text_content(), "a día día");
        assert_eq!(block.child(1).marks()[0].kind, "bold");
        e.undo().unwrap();
        assert_eq!(e.document().root(), &before);
    }
}
