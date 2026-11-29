//! The syntax tree as the launch reader asks it, in the terms TypeScript's parser gave it before: a call, a string
//! literal's cooked text, a template's head, where a pattern binds or assigns.

use tree_sitter::Node;

/// The source text of `n`.
pub fn text<'s>(n: Node<'_>, src: &'s str) -> &'s str {
    src.get(n.byte_range()).unwrap_or_default()
}

/// `n`'s named children but its comments.
pub fn named(n: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = n.walk();
    n.named_children(&mut cursor)
        .filter(|c| c.kind() != "comment")
        .collect()
}

pub fn field<'t>(n: Node<'t>, name: &str) -> Option<Node<'t>> {
    n.child_by_field_name(name)
}

/// Whether `a` is `b`.
pub fn same(a: Node<'_>, b: Option<Node<'_>>) -> bool {
    b.is_some_and(|b| b.id() == a.id())
}

/// A call with an argument list: a tagged template is no call.
pub fn is_call(n: Node<'_>) -> bool {
    n.kind() == "call_expression" && field(n, "arguments").is_some_and(|a| a.kind() == "arguments")
}

/// A call's arguments, none for anything else.
pub fn args(n: Node<'_>) -> Vec<Node<'_>> {
    field(n, "arguments")
        .filter(|a| is_call(n) && a.kind() == "arguments")
        .map(named)
        .unwrap_or_default()
}

pub fn is_ident(n: Node<'_>, src: &str, name: &str) -> bool {
    n.kind() == "identifier" && text(n, src) == name
}

/// A call of the identifier `name`.
pub fn calls(n: Node<'_>, src: &str, name: &str) -> bool {
    is_call(n) && field(n, "function").is_some_and(|f| is_ident(f, src, name))
}

/// A function's own scope boundary.
pub fn is_function_like(n: Node<'_>) -> bool {
    matches!(
        n.kind(),
        "function_declaration"
            | "generator_function_declaration"
            | "function_expression"
            | "generator_function"
            | "arrow_function"
            | "method_definition"
    )
}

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

/// The text of a string or template up to its first substitution, its escapes decoded.
fn cooked(n: Node<'_>, src: &str) -> String {
    let template = n.kind() == "template_string";
    let mut units: Vec<u16> = Vec::new();
    for part in named(n) {
        match part.kind() {
            "template_substitution" => break,
            "escape_sequence" => units.extend(escape(text(part, src))),
            _ if template => units.extend(
                text(part, src)
                    .replace("\r\n", "\n")
                    .replace('\r', "\n")
                    .encode_utf16(),
            ),
            _ => units.extend(text(part, src).encode_utf16()),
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

/// How a name in a destructuring pattern is reached: declared (a variable, a parameter, a catch or `for` binding), or
/// written to by an assignment.
#[derive(Debug, PartialEq, Eq)]
pub enum Ctx {
    Binding,
    Assignment,
    None,
}

/// Where `n` stands, climbed through every pattern position above it.
pub fn context(n: Node<'_>) -> Ctx {
    let mut c = n;
    while let Some(p) = c.parent() {
        let through = match p.kind() {
            "object_pattern" | "array_pattern" | "rest_pattern" => true,
            "pair_pattern" => same(c, field(p, "value")),
            "assignment_pattern" | "object_assignment_pattern" => same(c, field(p, "left")),
            _ => false,
        };
        if through {
            c = p;
            continue;
        }
        let binds = match p.kind() {
            "variable_declarator" => same(c, field(p, "name")),
            "formal_parameters" => true,
            "arrow_function" | "catch_clause" => same(c, field(p, "parameter")),
            "for_in_statement" => same(c, field(p, "left")) && field(p, "kind").is_some(),
            _ => false,
        };
        return if binds {
            Ctx::Binding
        } else if c.id() == n.id() {
            Ctx::None
        } else {
            Ctx::Assignment
        };
    }
    Ctx::None
}
