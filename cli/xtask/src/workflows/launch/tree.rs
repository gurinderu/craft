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
