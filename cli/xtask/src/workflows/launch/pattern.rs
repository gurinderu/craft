//! Whether a name in a destructuring pattern is declared or written to by an assignment — the distinction
//! TypeScript's tree draws as a binding element against an object or array literal.

use tree_sitter::Node;

use super::tree::{field, same};

/// Whether `n` is a name a declaration binds — a variable, a parameter, a catch or `for` binding — reached through
/// every pattern position above it; a name in an assignment's pattern is no binding.
pub fn binds(n: Node<'_>) -> bool {
    let mut c = n;
    while let Some(p) = c.parent() {
        let through = match p.kind() {
            "object_pattern" | "array_pattern" | "rest_pattern" => true,
            "pair_pattern" => same(c, field(p, "value")),
            "assignment_pattern" | "object_assignment_pattern" => same(c, field(p, "left")),
            _ => false,
        };
        if !through {
            return match p.kind() {
                "variable_declarator" => same(c, field(p, "name")),
                "formal_parameters" => true,
                "arrow_function" | "catch_clause" => same(c, field(p, "parameter")),
                "for_in_statement" => same(c, field(p, "left")) && field(p, "kind").is_some(),
                _ => false,
            };
        }
        c = p;
    }
    false
}
