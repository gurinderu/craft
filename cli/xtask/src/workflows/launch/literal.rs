//! A string literal's or a template's text as JavaScript reads it: its escapes decoded, a template's line breaks
//! normalized, up to its first substitution.

use tree_sitter::Node;

use super::tree::{named, text};

/// The text a string literal or a template with no substitution stands for.
pub fn literal(n: Node<'_>, src: &str) -> Option<String> {
    let plain = n.kind() == "string"
        || (n.kind() == "template_string"
            && !named(n).iter().any(|c| c.kind() == "template_substitution"));
    plain.then(|| cooked(n, src))
}

/// The written-out start of a name: a literal's text, or a template's text before its first substitution.
pub fn written(n: Node<'_>, src: &str) -> Option<String> {
    matches!(n.kind(), "string" | "template_string").then(|| cooked(n, src))
}

/// The text of a string or template up to its first substitution, its escapes decoded and its line breaks read as
/// one `\n` each — only a template holds a raw one.
fn cooked(n: Node<'_>, src: &str) -> String {
    let mut units: Vec<u16> = Vec::new();
    for part in named(n) {
        match part.kind() {
            "template_substitution" => break,
            "escape_sequence" => units.extend(escape(text(part, src))),
            _ => units.extend(
                text(part, src)
                    .replace("\r\n", "\n")
                    .replace('\r', "\n")
                    .encode_utf16(),
            ),
        }
    }
    String::from_utf16_lossy(&units)
}

/// What one escape sequence stands for, in UTF-16 code units; one it does not know stands for its character.
fn escape(seq: &str) -> Vec<u16> {
    let body = seq.strip_prefix('\\').unwrap_or(seq);
    let unit = |code: u32| match char::from_u32(code) {
        Some(c) => c.encode_utf16(&mut [0; 2]).to_vec(),
        None => u16::try_from(code).map(|u| vec![u]).unwrap_or_default(),
    };
    let hex = |h: &str| u32::from_str_radix(h.trim_matches(['{', '}']), 16).ok();
    let as_written = || body.encode_utf16().collect();
    match body.chars().next() {
        Some('n') => unit(0x0A),
        Some('t') => unit(0x09),
        Some('r') => unit(0x0D),
        Some('b') => unit(0x08),
        Some('f') => unit(0x0C),
        Some('v') => unit(0x0B),
        Some('0') if body.len() == 1 => unit(0),
        Some('x' | 'u') => body.get(1..).and_then(hex).map_or_else(as_written, unit),
        Some('\r' | '\n' | '\u{2028}' | '\u{2029}') => Vec::new(),
        _ => as_written(),
    }
}

#[cfg(test)]
mod tests {
    use tree_sitter::Parser;

    use super::{literal, written};

    /// What `literal` and `written` read of the value in `x = <value>`.
    fn read(value: &str) -> (Option<String>, Option<String>) {
        let src = format!("x = {value}");
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_javascript::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(&src, None).unwrap();
        let assign = tree
            .root_node()
            .named_child(0)
            .unwrap()
            .named_child(0)
            .unwrap();
        let v = assign.child_by_field_name("right").unwrap();
        (literal(v, &src), written(v, &src))
    }

    fn cooked(value: &str) -> String {
        read(value).0.unwrap()
    }

    #[test]
    fn a_literal_reads_as_javascript_cooks_it() {
        assert_eq!(
            cooked(r"'a\nb\tc\rd\be\ff\vg\0h'"),
            "a\nb\tc\rd\u{8}e\u{c}f\u{b}g\0h"
        );
        assert_eq!(
            cooked(r"'\x41\u0042\u{43}\u{1F600}\uD83D\uDE00'"),
            "ABC😀😀"
        );
        assert_eq!(
            cooked("'a\\\nb'"),
            "ab",
            "a line continuation stands for nothing"
        );
        assert_eq!(cooked(r"'\q\'\\'"), "q'\\");
        assert_eq!(
            cooked(r"'\01'"),
            "01",
            "a legacy octal escape is read as written"
        );
        assert_eq!(cooked(r#""craft:review""#), "craft:review");
    }

    #[test]
    fn a_template_is_a_literal_only_without_a_substitution_and_its_line_breaks_are_cooked() {
        assert_eq!(
            read("`craft:x`"),
            (Some("craft:x".to_owned()), Some("craft:x".to_owned()))
        );
        assert_eq!(cooked("`a\r\nb\rc`"), "a\nb\nc");
        assert_eq!(cooked("'a\\\r\nb'"), "ab");
        let (lit, head) = read("`craft:${n}tail`");
        assert_eq!((lit, head.as_deref()), (None, Some("craft:")));
        assert_eq!(read("`${n}`"), (None, Some(String::new())));
        assert_eq!(read("name"), (None, None));
    }
}
