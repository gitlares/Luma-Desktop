//! Literal, paragraph-local matches in GPDoc's UTF-16 coordinates.
use gpdoc::{DocPos, Document, Edit, Selection};
use std::ops::Range;

#[derive(Default, Clone, Copy)]
pub struct Options {
    pub ignore_case: bool,
    pub whole_words: bool,
}

// Keep one scalar per input character. Never replace part of an expanded mapping.
fn fold(text: &str) -> String {
    text.chars()
        .map(|c| {
            let mut lower = c.to_lowercase();
            let first = lower.next().unwrap();
            if lower.next().is_some() { c } else { first }
        })
        .collect()
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || matches!(c, '\u{0300}'..='\u{036f}')
}

pub fn matches(doc: &Document, term: &str, options: Options) -> Vec<Range<DocPos>> {
    if term.is_empty() {
        return vec![];
    }
    let mut hits = vec![];
    let folded_term = options.ignore_case.then(|| fold(term));
    let needle = folded_term.as_deref().unwrap_or(term);
    let width = needle.chars().count();
    for (before, block) in doc.iter_blocks() {
        let text = block.text_content();
        let folded = options.ignore_case.then(|| fold(&text));
        let haystack = folded.as_deref().unwrap_or(&text);
        // Lowercasing can change byte lengths. Walk the original once for both
        // word boundaries and GPDoc offsets, without a per-character index.
        let mut chars = text.chars();
        let mut advance = |count| {
            if count > 0 {
                chars.nth(count - 1);
            }
            text.len() - chars.as_str().len()
        };
        let mut last = 0;
        let mut original = 0;
        let mut pos = before.0 + 1;
        for (start, _) in haystack.match_indices(needle) {
            let end = start + needle.len();
            let (a, b) = if folded.is_some() {
                let a = advance(haystack[last..start].chars().count());
                (a, advance(width))
            } else {
                (start, end)
            };
            pos += text[original..a].encode_utf16().count();
            let next = pos + text[a..b].encode_utf16().count();
            if !options.whole_words
                || !(text[..a].chars().next_back().is_some_and(word)
                    || text[b..].chars().next().is_some_and(word))
            {
                hits.push(DocPos(pos)..DocPos(next));
            }
            pos = next;
            original = b;
            last = end;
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
        let hits = matches(e.document(), "sol", Options::default());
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
        assert!(matches(e.document(), "", Options::default()).is_empty());
    }
    #[test]
    fn filters_keep_original_ranges() {
        let mut e = gpdoc::Editor::from_config(&crate::config()).unwrap();
        e.paste_text("😀K Árbol árbol_ arbol ÁRBOL! árbol2 árbol\u{301}")
            .unwrap();
        let opts = Options {
            ignore_case: true,
            whole_words: true,
        };
        assert_eq!(
            matches(e.document(), "árbol", opts),
            [DocPos(5)..DocPos(10), DocPos(24)..DocPos(29)]
        );
        assert_eq!(matches(e.document(), "k", opts), [DocPos(3)..DocPos(4)]);
        assert_eq!(
            matches(
                e.document(),
                "árbol",
                Options {
                    ignore_case: false,
                    ..opts
                }
            )
            .len(),
            0
        );
        assert_eq!(
            matches(
                e.document(),
                "árbol",
                Options {
                    whole_words: false,
                    ..opts
                }
            )
            .len(),
            5
        );
    }
    #[test]
    fn styled_replacements_undo_as_one() {
        let mut e=gpdoc::Editor::from_json(&crate::config(),r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"a "},{"type":"text","text":"LU","marks":[{"type":"bold"}]},{"type":"text","text":"z luz"}]}]}"#).unwrap();
        let before = e.document().root().clone();
        let mut tx = e.transaction();
        for r in matches(
            e.document(),
            "luz",
            Options {
                ignore_case: true,
                whole_words: true,
            },
        )
        .into_iter()
        .rev()
        {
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
