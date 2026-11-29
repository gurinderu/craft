//! Where a name in a destructuring pattern stands: declared, or written to by an assignment — the distinction
//! TypeScript's tree draws as a binding element against an object or array literal.

use tree_sitter::Node;

use super::tree::{field, same};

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
