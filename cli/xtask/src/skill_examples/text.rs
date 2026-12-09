//! A rough lexical reading of Rust lines, enough to tell code from comments: what the skips and marks look at.

/// What the scanner is inside, carried from one line to the next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum In {
    Code,
    Str,
    Block,
}

/// Each line's code: comments taken out and string literals emptied (their quotes kept), a block comment carried
/// across lines. Char literals are not read (a lifetime looks like one); a `"` in one is rare enough to bear.
pub fn code_lines(lines: &[String]) -> Vec<String> {
    let mut state = In::Code;
    lines
        .iter()
        .map(|line| {
            let mut out = String::new();
            let mut chars = line.chars().peekable();
            while let Some(c) = chars.next() {
                match (state, c, chars.peek().copied()) {
                    (In::Code, '/', Some('/')) => break,
                    (In::Code, '/', Some('*')) | (In::Block, '*', Some('/')) => {
                        chars.next();
                        state = if state == In::Code {
                            In::Block
                        } else {
                            In::Code
                        };
                        out.push(' ');
                    }
                    (In::Code | In::Str, '"', _) => {
                        state = if state == In::Code { In::Str } else { In::Code };
                        out.push('"');
                    }
                    (In::Str, '\\', _) => {
                        chars.next();
                    }
                    (In::Code, c, _) => out.push(c),
                    (In::Str | In::Block, _, _) => {}
                }
            }
            out
        })
        .collect()
}

/// A whole-line `//` comment's text, trimmed; not a doc comment (`///`, `//!`).
pub fn line_comment(line: &str) -> Option<&str> {
    let text = line.trim_start().strip_prefix("//")?;
    (!text.starts_with(['/', '!'])).then(|| text.trim())
}
