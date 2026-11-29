//! `workflow` handed on, and where a site stands in the script.

use tree_sitter::Node;

use super::pattern::{Ctx, context};
use super::tree::{field, is_call, same};

/// `workflow` used as a value other than a call's callee or argument is a launch this reader cannot follow; a
/// declaration or property name that merely spells the word is no use.
pub fn handed_on(n: Node<'_>) -> bool {
    let parent = n.parent();
    let kind = parent.map(|p| p.kind());
    match n.kind() {
        "identifier" => {
            let Some(p) = parent else { return true };
            let callee = is_call(p) && same(n, field(p, "function"));
            let argument = p.kind() == "arguments" && p.parent().is_some_and(is_call);
            let declared = matches!(
                p.kind(),
                "function_declaration" | "generator_function_declaration"
            ) && same(n, field(p, "name"));
            !(callee || argument || declared || context(n) == Ctx::Binding)
        }
        "shorthand_property_identifier" | "statement_identifier" => true,
        "shorthand_property_identifier_pattern" => context(n) != Ctx::Binding,
        "property_identifier" => match kind {
            Some("member_expression" | "pair") => false,
            Some("pair_pattern") => parent.is_some_and(|p| context(p) == Ctx::Binding),
            _ => true,
        },
        _ => false,
    }
}

/// The 1-based line of `at` past the wrapper's head line: line breaks counted as TypeScript counts them.
pub fn line_of(src: &str, at: usize) -> usize {
    let before = src.get(..at).unwrap_or_default();
    let crlf = before.matches("\r\n").count();
    before
        .chars()
        .filter(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
        .count()
        - crlf
}
