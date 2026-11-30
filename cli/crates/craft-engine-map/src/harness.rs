//! The Workflow tool's line numbers for an engine file (realm @nick/craft, #348): it cuts the
//! `export const meta = {…}` statement out and runs the rest with one wrapper line in its place, so a line it reports
//! after meta is the file line less the meta statement's lines but one. Read from the shipped text, never a fixed
//! count: meta grows with its description.

use regex::Regex;

/// 1-based, inclusive.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// The index just past the comment opened at `i` and closed by `close`, or the end of the text; a line comment
/// stops before its newline.
fn past_comment(text: &[u8], i: usize, close: &[u8]) -> usize {
    let from = i + 2;
    let found = text
        .get(from..)
        .and_then(|rest| rest.windows(close.len()).position(|w| w == close));
    found.map_or(text.len(), |n| {
        from + n + if close == b"\n" { 0 } else { close.len() }
    })
}

/// The index just past the string or comment that `i` opens, or `i + 1`.
fn skip_quoted(text: &[u8], i: usize) -> usize {
    match text.get(i..i + 2) {
        Some(b"//") => return past_comment(text, i, b"\n"),
        Some(b"/*") => return past_comment(text, i, b"*/"),
        _ => {}
    }
    let Some(&quote) = text.get(i).filter(|c| matches!(c, b'\'' | b'"' | b'`')) else {
        return i + 1;
    };
    let mut j = i + 1;
    while let Some(&c) = text.get(j).filter(|c| **c != quote) {
        j += if c == b'\\' { 2 } else { 1 };
    }
    j + 1
}

/// The lines of the top-level `export const meta = {…}` statement, `None` when the file has none.
pub fn meta_span(text: &str) -> Option<Span> {
    let re = Regex::new(r"(?m)^export const meta[[\s\x{FEFF}]--\x{85}]*=[[\s\x{FEFF}]--\x{85}]*\{")
        .ok()?;
    let m = re.find(text)?;
    let bytes = text.as_bytes();
    let (mut depth, mut i) = (0usize, m.end() - 1);
    while let Some(&ch) = bytes.get(i) {
        if ch == b'{' {
            depth += 1;
        } else if ch == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                break;
            }
        }
        i = if ch == b'{' || ch == b'}' {
            i + 1
        } else {
            skip_quoted(bytes, i)
        };
    }
    // `text.slice(0, at).split('\n').length`.
    let line_at = |at: usize| {
        bytes
            .get(..at.min(bytes.len()))
            .unwrap_or_default()
            .split(|b| *b == b'\n')
            .count()
    };
    Some(Span {
        start: line_at(m.start()),
        end: line_at(i),
    })
}

/// The file line the harness calls `line`, excluding the wrapper that stands where meta was.
pub fn file_line(text: &str, line: usize) -> Result<usize, crate::LookupError> {
    let Some(span) = meta_span(text).filter(|s| line >= s.start) else {
        return Ok(line);
    };
    if line == span.start {
        return Err(crate::LookupError::WrapperLine(line));
    }
    line.checked_add(span.end - span.start)
        .ok_or(crate::LookupError::LineOverflow(line))
}
