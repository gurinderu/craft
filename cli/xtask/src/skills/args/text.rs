//! A body's text cut where the forms are read: paragraphs, and an object's inside at its top-level commas.

/// Each paragraph of `text` with its byte offset: runs of lines up to a blank one.
pub(in crate::skills) fn paragraphs(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut begin: Option<usize> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let blank = line.trim().is_empty();
        match (begin, blank) {
            (None, false) => begin = Some(offset),
            (Some(b), true) => {
                out.push((b, text.get(b..offset).unwrap_or_default()));
                begin = None;
            }
            _ => {}
        }
        offset += line.len();
    }
    if let Some(b) = begin {
        out.push((b, text.get(b..).unwrap_or_default()));
    }
    out
}

/// `inner` split at its commas outside brackets, braces, parentheses, angle brackets and quotes.
pub(super) fn top_level(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut quote, mut from) = (0_i32, None::<char>, 0);
    for (i, c) in inner.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '\'' | '"') => quote = Some(c),
            (None, '[' | '{' | '(' | '<') => depth += 1,
            (None, ']' | '}' | ')' | '>') => depth -= 1,
            (None, ',') if depth == 0 => {
                parts.push(inner.get(from..i).unwrap_or_default());
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(inner.get(from..).unwrap_or_default());
    parts
}
