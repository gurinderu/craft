//! Decoding Rust string literals (`"..."` and raw `r#"..."#`) to the string values the binary
//! holds at runtime, so multiline `\`-continued strings and escape sequences cannot hide a skill
//! reference from the delivery scanner.

use std::iter::Peekable;
use std::str::Chars;

/// The slice between the opening `"` and closing `"` of a string literal, or `None` if malformed.
fn inner(lit: &str) -> Option<&str> {
    let open = lit.find('"')?;
    let close = lit.rfind('"')?;
    lit.get(open + 1..close)
}

/// Decodes a Rust raw string literal (`r"..."`, `r#"..."#`, ...), stripping its delimiters.
pub fn raw(lit: &str) -> String {
    inner(lit).unwrap_or(lit).to_owned()
}

/// Decodes a regular, byte, or C Rust string literal (`"..."`, `b"..."`, `c"..."`), unescaping
/// Rust escape sequences and collapsing `\`-newline string continuations per the Rust Reference.
pub fn quoted(lit: &str) -> String {
    let Some(body) = inner(lit) else {
        return lit.to_owned();
    };
    let allow_high_hex = lit.starts_with("b\"") || lit.starts_with("c\"");
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        decode_escape(&mut chars, &mut out, allow_high_hex);
    }
    out
}

fn decode_escape(chars: &mut Peekable<Chars<'_>>, out: &mut String, allow_high_hex: bool) {
    match chars.next() {
        Some('n') => out.push('\n'),
        Some('r') => out.push('\r'),
        Some('t') => out.push('\t'),
        Some('\\') | None => out.push('\\'),
        Some('0') => out.push('\0'),
        Some('\'') => out.push('\''),
        Some('"') => out.push('"'),
        Some('\n') => skip_continuation_ws(chars),
        Some('\r') if chars.peek() == Some(&'\n') => {
            chars.next();
            skip_continuation_ws(chars);
        }
        Some('x') => decode_hex_byte(chars, out, allow_high_hex),
        Some('u') => decode_unicode(chars, out),
        Some(other) => {
            out.push('\\');
            out.push(other);
        }
    }
}

/// Rust Reference `STRING_CONTINUE`: discards spaces, horizontal tabs, line feeds and carriage
/// returns immediately following `\` + newline.
fn skip_continuation_ws(chars: &mut Peekable<Chars<'_>>) {
    while chars
        .peek()
        .is_some_and(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
    {
        chars.next();
    }
}

fn decode_hex_byte(chars: &mut Peekable<Chars<'_>>, out: &mut String, allow_high_hex: bool) {
    let Some(h1) = chars.next() else {
        out.push_str("\\x");
        return;
    };
    let Some(h2) = chars.next() else {
        out.push_str("\\x");
        out.push(h1);
        return;
    };
    if let (Some(d1), Some(d2)) = (h1.to_digit(16), h2.to_digit(16))
        && let Ok(byte) = u8::try_from(d1 * 16 + d2)
    {
        if byte <= 0x7f {
            out.push(char::from(byte));
            return;
        }
        if allow_high_hex {
            out.push(char::REPLACEMENT_CHARACTER);
            return;
        }
    }
    out.push_str("\\x");
    out.push(h1);
    out.push(h2);
}

fn decode_unicode(chars: &mut Peekable<Chars<'_>>, out: &mut String) {
    if chars.peek() != Some(&'{') {
        out.push_str("\\u");
        return;
    }
    chars.next();
    let mut raw = String::new();
    let mut hex = String::new();
    let mut closed = false;
    for c in chars.by_ref() {
        if c == '}' {
            closed = true;
            break;
        }
        raw.push(c);
        if c != '_' {
            hex.push(c);
        }
    }
    if closed
        && raw.starts_with(|c: char| c.is_ascii_hexdigit())
        && raw.chars().all(|c| c.is_ascii_hexdigit() || c == '_')
        && hex.len() <= 6
        && let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
    {
        out.push(ch);
    } else {
        out.push_str("\\u{");
        out.push_str(&raw);
        if closed {
            out.push('}');
        }
    }
}
