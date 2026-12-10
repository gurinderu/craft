//! Each line of a block as an item or a statement, read from its tree-sitter syntax tree: what the shape hoists and
//! what it wraps.

use tree_sitter::{Node, Parser, Tree};

/// Macros invoked where an item stands: their invocation is an item, not a statement.
const ITEM_MACROS: &[&str] = &[
    "proptest",
    "bitflags",
    "thread_local",
    "mock",
    "criterion_group",
    "criterion_main",
    "fuzz_target",
    "include_proto",
];

/// What a line holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Item,
    Stmt,
}

pub fn parse(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;
    parser.parse(text, None)
}

/// The name a macro invocation is called by: the last segment of its path.
fn macro_name<'a>(n: Node<'_>, src: &'a str) -> &'a str {
    let name = n
        .child_by_field_name("macro")
        .map(|m| m.child_by_field_name("name").unwrap_or(m));
    name.and_then(|m| src.get(m.byte_range()))
        .unwrap_or_default()
}

fn item_macro(n: Node<'_>, src: &str) -> bool {
    let call = if n.kind() == "expression_statement" {
        n.named_child(0)
    } else {
        Some(n)
    };
    call.filter(|c| c.kind() == "macro_invocation")
        .is_some_and(|c| ITEM_MACROS.contains(&macro_name(c, src)))
}

/// A top-level node's role; `None` for what goes with the next node (an attribute, a comment).
fn role(n: Node<'_>, src: &str) -> Option<Role> {
    match n.kind() {
        "attribute_item" | "line_comment" | "block_comment" => None,
        "let_declaration" | "empty_statement" => Some(Role::Stmt),
        "expression_statement" | "macro_invocation" if !item_macro(n, src) => Some(Role::Stmt),
        _ => Some(Role::Item),
    }
}

/// Each line's role, or `None` when a line holds both an item and a statement or the parse failed.
pub fn roles(tree: &Tree, src: &str, rows: usize) -> Option<Vec<Option<Role>>> {
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let mut out = vec![None; rows];
    let mut pending: Option<usize> = None;
    let mut cursor = root.walk();
    for n in root.named_children(&mut cursor) {
        let start = pending.unwrap_or(n.start_position().row);
        let Some(r) = role(n, src) else {
            pending.get_or_insert(start);
            continue;
        };
        pending = None;
        for row in out.get_mut(start..=n.end_position().row)? {
            if row.is_some_and(|had| had != r) {
                return None;
            }
            *row = Some(r);
        }
    }
    Some(out)
}

/// Where a body of the block's own runs, from its first (row, column) to past its last.
pub type Body = ((usize, usize), (usize, usize));

fn span(n: Node<'_>) -> Body {
    let (s, e) = (n.start_position(), n.end_position());
    ((s.row, s.column), (e.row, e.column))
}

/// How a macro's arguments are read again as Rust: as a call's arguments, an array's (`vec![x; n]`), statements.
const READINGS: [(&str, &str); 3] = [
    ("fn _f(){_g(", ");}"),
    ("fn _f(){let _=[", "];}"),
    ("fn _f(){", "}"),
];

/// The bodies among a macro's arguments, tokens to tree-sitter, read again as Rust; unread, they count whole.
fn in_macro(n: Node<'_>, src: &str) -> Vec<Body> {
    let mut cursor = n.walk();
    let Some(args) = n.children(&mut cursor).find(|c| c.kind() == "token_tree") else {
        return Vec::new();
    };
    let inner = src
        .get(args.start_byte() + 1..args.end_byte().saturating_sub(1))
        .unwrap_or_default();
    let (row, column) = (args.start_position().row, args.start_position().column + 1);
    for (open, close) in READINGS {
        let again = format!("{open}{inner}{close}");
        let Some(tree) = parse(&again).filter(|t| !t.root_node().has_error()) else {
            continue;
        };
        let back = |(r, c): (usize, usize)| match r {
            0 => (row, (c + column).saturating_sub(open.len())),
            _ => (row + r, c),
        };
        return nested(&tree, &again)
            .into_iter()
            .map(|(s, e)| (back(s), back(e)))
            .collect();
    }
    vec![span(args)]
}

/// Each closure, async block and function nested in another node, those among a macro's arguments included: a `?`
/// there answers to that body's own return type, not the wrapper's.
pub fn nested(tree: &Tree, src: &str) -> Vec<Body> {
    let root = tree.root_node();
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let own_body = matches!(n.kind(), "closure_expression" | "async_block")
            || (n.kind() == "function_item" && n.parent().is_some_and(|p| p != root));
        if own_body {
            out.push(span(n));
        }
        if n.kind() == "macro_invocation" {
            out.extend(in_macro(n, src));
        }
        let mut cursor = n.walk();
        stack.extend(n.children(&mut cursor));
    }
    out.sort_unstable();
    out
}
