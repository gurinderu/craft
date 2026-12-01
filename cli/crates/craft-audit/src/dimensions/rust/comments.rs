//! A Rust file's text with its comments cut, string, raw string and char literals kept whole, so a
//! `//` or `/*` inside one starts no comment, and a quote inside a comment starts no literal.

/// `text` with each `//` comment cut to its line's end and each `/* */` comment, its nested ones
/// with it, cut to one space; literals kept whole.
pub(super) fn without_comments(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        let end = match c {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = find(b, i, b"\n").unwrap_or(b.len());
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                out.push(b' ');
                i = block_end(b, i);
                continue;
            }
            b'"' => string_end(b, i + 1),
            b'\'' => char_end(b, i),
            b'r' if raw_start(b, i) => raw_end(b, i),
            _ => i + 1,
        };
        out.extend_from_slice(b.get(i..end).unwrap_or_default());
        i = end;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Past the block comment opening at `i`, the comments nested in it included, or the text's end.
fn block_end(b: &[u8], i: usize) -> usize {
    let mut depth = 0_usize;
    let mut j = i;
    while let Some(&c) = b.get(j) {
        match (c, b.get(j + 1)) {
            (b'/', Some(b'*')) => {
                depth += 1;
                j += 2;
            }
            (b'*', Some(b'/')) => {
                depth = depth.saturating_sub(1);
                j += 2;
                if depth == 0 {
                    return j;
                }
            }
            _ => j += 1,
        }
    }
    b.len()
}

/// Where `pat` first starts at or after `from`.
fn find(b: &[u8], from: usize, pat: &[u8]) -> Option<usize> {
    b.get(from..)?
        .windows(pat.len())
        .position(|w| w == pat)
        .map(|n| from + n)
}

fn ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// Past the `"` closing a string whose text starts at `from`, or the text's end.
fn string_end(b: &[u8], from: usize) -> usize {
    let mut j = from;
    while let Some(&c) = b.get(j) {
        match c {
            b'\\' => j += 2,
            b'"' => return j + 1,
            _ => j += 1,
        }
    }
    b.len()
}

/// How many bytes the UTF-8 character led by `lead` takes.
fn utf8_len(lead: u8) -> usize {
    match lead.leading_ones() {
        0 | 1 => 1,
        n => n as usize,
    }
}

/// Past a char literal opening at `i`, or past the `'` alone when it opens a lifetime.
fn char_end(b: &[u8], i: usize) -> usize {
    match b.get(i + 1) {
        Some(b'\\') => find(b, i + 3, b"'").map_or(i + 1, |n| n + 1),
        Some(&lead) => {
            let close = i + 1 + utf8_len(lead);
            if b.get(close) == Some(&b'\'') {
                close + 1
            } else {
                i + 1
            }
        }
        None => i + 1,
    }
}

/// Whether the `r` at `i` opens a raw string (`r"`, `r#"`, `br"`, `cr"`), not ends a name.
fn raw_start(b: &[u8], i: usize) -> bool {
    let before = |at: usize| at.checked_sub(1).and_then(|p| b.get(p).copied());
    let free = |at: usize| before(at).is_none_or(|c| !ident(c));
    let prefixed = free(i) || (matches!(before(i), Some(b'b' | b'c')) && free(i - 1));
    let hashes = hashes(b, i);
    prefixed && b.get(i + 1 + hashes) == Some(&b'"')
}

/// How many `#` follow the `r` at `i`.
fn hashes(b: &[u8], i: usize) -> usize {
    b.get(i + 1..)
        .unwrap_or_default()
        .iter()
        .take_while(|&&c| c == b'#')
        .count()
}

/// Past the raw string opening at `i`, or the text's end.
fn raw_end(b: &[u8], i: usize) -> usize {
    let hashes = hashes(b, i);
    let mut close = vec![b'"'];
    close.resize(1 + hashes, b'#');
    find(b, i + 2 + hashes, &close).map_or(b.len(), |n| n + close.len())
}

#[cfg(test)]
mod tests;
