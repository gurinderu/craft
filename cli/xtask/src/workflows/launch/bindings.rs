//! The script's own literal bindings: a name an agent type may be set by stands for a literal only while it is
//! declared once, to that literal, and never assigned after — the bundler writes an engine's top-level `const` as
//! `var` (integrations/shared/build-engines.mjs), and the shipped script is what is read.

use std::collections::{BTreeMap, BTreeSet};

use tree_sitter::Node;

use super::literal::literal;
use super::tree::{field, named, text};

/// Each declared name with the literal of every declaration of it; `None` for one with no string literal, or a
/// `let`/`var` the script assigns anywhere.
pub fn literal_bindings(root: Node<'_>, src: &str) -> BTreeMap<String, Vec<Option<String>>> {
    let assigned = assigned_names(root, src);
    let mut out: BTreeMap<String, Vec<Option<String>>> = BTreeMap::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if let Some((name, value)) = declaration(n, src, &assigned) {
            out.entry(name).or_default().push(value);
        }
        stack.extend(named(n).into_iter().rev());
    }
    out
}

/// A declaration of one plain name at `n`, with its literal when it binds one.
fn declaration(
    n: Node<'_>,
    src: &str,
    assigned: &BTreeSet<String>,
) -> Option<(String, Option<String>)> {
    let plain = |id: Option<Node<'_>>| {
        id.filter(|i| i.kind() == "identifier")
            .map(|i| text(i, src).to_owned())
    };
    match n.kind() {
        "variable_declarator" => {
            let name = plain(field(n, "name"))?;
            let constant = n
                .parent()
                .filter(|p| p.kind() == "lexical_declaration")
                .and_then(|p| field(p, "kind"))
                .is_some_and(|k| text(k, src) == "const");
            let fixed = constant || !assigned.contains(&name);
            let value = field(n, "value")
                .filter(|_| fixed)
                .and_then(|v| literal(v, src));
            Some((name, value))
        }
        "catch_clause" => Some((plain(field(n, "parameter"))?, None)),
        "for_in_statement" if field(n, "kind").is_some() => Some((plain(field(n, "left"))?, None)),
        _ => None,
    }
}

/// Every name the script assigns after its declaration: `T = …`, `T += …`, `T++`, `--T`, a destructuring target or
/// a `for (T of …)` head.
fn assigned_names(root: Node<'_>, src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if let Some(target) = assignment_target(n) {
            targets(target, src, &mut out);
        }
        stack.extend(named(n));
    }
    out
}

/// What `n` assigns to, if it is an assignment.
fn assignment_target(n: Node<'_>) -> Option<Node<'_>> {
    match n.kind() {
        "assignment_expression" | "augmented_assignment_expression" => field(n, "left"),
        "update_expression" => field(n, "argument"),
        "for_in_statement" if field(n, "kind").is_none() => field(n, "left"),
        _ => None,
    }
}

/// The names an assignment target writes: a member is no name; any other shape is read whole, its defaults too.
fn targets(t: Node<'_>, src: &str, out: &mut BTreeSet<String>) {
    match t.kind() {
        "identifier"
        | "shorthand_property_identifier"
        | "shorthand_property_identifier_pattern" => {
            out.insert(text(t, src).to_owned());
        }
        "pair" | "pair_pattern" => {
            if let Some(v) = field(t, "value") {
                targets(v, src, out);
            }
        }
        "object_assignment_pattern" => {
            if let Some(left) = field(t, "left") {
                targets(left, src, out);
            }
        }
        "member_expression" | "subscript_expression" => {}
        _ => {
            for c in named(t) {
                targets(c, src, out);
            }
        }
    }
}
