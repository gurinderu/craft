//! The module specifiers a JavaScript or TypeScript module loads at run time, read from its syntax tree: static
//! imports and re-exports (not type-only ones, which compile away), literal dynamic `import()`s, and the `import()`s
//! a comment names (`JSDoc` types, which a type checker resolves, so the module must be there).

use regex::Regex;
use tree_sitter::{Node, Parser};

/// The grammar `file` is read with: TypeScript for `.ts`, `.mts` and `.cts` (declaration files included),
/// JavaScript otherwise.
fn language(file: &str) -> tree_sitter::Language {
    if [".ts", ".mts", ".cts"]
        .iter()
        .any(|ext| file.ends_with(ext))
    {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    } else {
        tree_sitter_javascript::LANGUAGE.into()
    }
}

/// The specifiers `text` (the module `file`) loads: the static ones in order, then the dynamic ones in order.
/// Refused when its syntax tree has an error: an import in the part not read would go unseen.
pub fn value_imports_of(file: &str, text: &str) -> Result<Vec<String>, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&language(file))
        .map_err(|e| format!("{file}: {e}"))?;
    let tree = parser
        .parse(text, None)
        .ok_or_else(|| format!("{file}: the parser returned no tree"))?;
    let root = tree.root_node();
    if root.has_error() {
        return Err(format!(
            "{file}: its syntax tree has an error, so an import in it could go unread"
        ));
    }
    let comment = Regex::new(r#"(?-u:\b)import\((?-u:\s)*['"]([^'"]+)['"](?-u:\s)*\)"#)
        .map_err(|e| e.to_string())?;
    let mut read = Read {
        text,
        comment,
        statics: Vec::new(),
        dynamics: Vec::new(),
    };
    read.visit(root);
    read.dynamics.sort_by_key(|(at, _)| *at);
    Ok(read
        .statics
        .into_iter()
        .chain(read.dynamics.into_iter().map(|(_, s)| s))
        .collect())
}

struct Read<'a> {
    text: &'a str,
    comment: Regex,
    statics: Vec<String>,
    /// With the byte offset each is written at: a comment's and the code's come in one text order.
    dynamics: Vec<(usize, String)>,
}

impl Read<'_> {
    fn of(&self, node: Node<'_>) -> &str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    /// A string literal's text between its quotes, as written.
    fn literal(&self, node: Node<'_>) -> Option<String> {
        let raw = self.of(node);
        let inner = raw.get(1..raw.len().checked_sub(1)?)?;
        (node.kind() == "string" && !inner.is_empty()).then(|| inner.to_owned())
    }

    /// Whether the statement is `import type …` or `export type … from`.
    fn type_only(node: Node<'_>) -> bool {
        let mut cursor = node.walk();
        node.children(&mut cursor)
            .any(|c| !c.is_named() && c.kind() == "type")
    }

    fn visit(&mut self, root: Node<'_>) {
        let mut cursor = root.walk();
        loop {
            self.read_node(cursor.node());
            if cursor.goto_first_child() {
                continue;
            }
            // The subtree is finished. Climb until there is a sibling left to visit.
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return;
                }
            }
        }
    }

    fn read_node(&mut self, node: Node<'_>) {
        match node.kind() {
            "import_statement" | "export_statement" => {
                if let Some(source) = node.child_by_field_name("source")
                    && !Self::type_only(node)
                    && let Some(spec) = self.literal(source)
                {
                    self.statics.push(spec);
                }
            }
            "call_expression" => self.dynamic(node),
            "comment" => {
                let found: Vec<(usize, String)> = self
                    .comment
                    .captures_iter(self.of(node))
                    .filter_map(|c| {
                        Some((
                            node.start_byte() + c.get(0)?.start(),
                            c.get(1)?.as_str().to_owned(),
                        ))
                    })
                    .collect();
                self.dynamics.extend(found);
            }
            _ => {}
        }
    }

    /// `import('<literal>')`: one argument, a plain string.
    fn dynamic(&mut self, node: Node<'_>) {
        let Some(callee) = node.child_by_field_name("function") else {
            return;
        };
        let Some(args) = node.child_by_field_name("arguments") else {
            return;
        };
        if callee.kind() != "import" || args.named_child_count() != 1 {
            return;
        }
        if let Some(spec) = args.named_child(0).and_then(|a| self.literal(a)) {
            self.dynamics.push((node.start_byte(), spec));
        }
    }
}

#[cfg(test)]
mod tests;
