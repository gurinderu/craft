//! The walk over a module's syntax tree that collects what it imports.

use regex::Regex;
use tree_sitter::Node;

use super::Import;

/// The nodes whose whole subtree is a type: an `import()` under one is resolved by a checker, never loaded.
const TYPE_CONTEXTS: [&str; 7] = [
    "type_annotation",
    "type_alias_declaration",
    "type_query",
    "type_arguments",
    "type_parameters",
    "interface_declaration",
    "implements_clause",
];

pub(super) struct Read<'a> {
    text: &'a str,
    comment: Regex,
    /// Whether the module is a declaration file, every import of which is type-only.
    declarations: bool,
    pub(super) statics: Vec<Import>,
    /// With the byte offset each is written at: a comment's and the code's come in one text order.
    pub(super) dynamics: Vec<(usize, Import)>,
    /// The first specifier written with an escape, as written.
    pub(super) escaped: Option<String>,
    /// The first `import()` or `require()` (the callee) whose argument is no literal the scan can read (a name, an
    /// expression, a template with a substitution or an escape), with the argument as written: the module it loads
    /// cannot be known, so it can be neither packaged nor counted as reached.
    pub(super) unreadable: Option<(&'static str, String)>,
}

impl<'a> Read<'a> {
    pub(super) fn new(text: &'a str, comment: Regex, declarations: bool) -> Self {
        Read {
            text,
            comment,
            declarations,
            statics: Vec::new(),
            dynamics: Vec::new(),
            escaped: None,
            unreadable: None,
        }
    }

    fn of(&self, node: Node<'_>) -> &str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    fn import(&self, spec: String, value: bool) -> Import {
        Import {
            spec,
            value: value && !self.declarations,
        }
    }

    /// A string literal's text between its quotes, as written; one with an escape is kept aside to be refused.
    fn literal(&mut self, node: Node<'_>) -> Option<String> {
        if node.kind() != "string" {
            return None;
        }
        let mut cursor = node.walk();
        if node
            .named_children(&mut cursor)
            .any(|c| c.kind() == "escape_sequence")
        {
            let written = self.of(node).to_owned();
            self.escaped.get_or_insert(written);
            return None;
        }
        let raw = self.of(node);
        let inner = raw.get(1..raw.len().checked_sub(1)?)?;
        (!inner.is_empty()).then(|| inner.to_owned())
    }

    /// A template literal of plain text alone, by its value: no substitution and no escape, so it is its source text.
    fn template(&self, node: Node<'_>) -> Option<String> {
        let mut cursor = node.walk();
        if node
            .named_children(&mut cursor)
            .any(|c| c.kind() != "string_fragment")
        {
            return None;
        }
        let raw = self.of(node);
        let inner = raw.get(1..raw.len().checked_sub(1)?)?;
        (!inner.is_empty()).then(|| inner.to_owned())
    }

    /// The specifier an `import()` or `require()` argument names; one the scan cannot read is kept aside to be refused.
    fn specifier(&mut self, callee: &'static str, arg: Node<'_>) -> Option<String> {
        if arg.kind() == "string" {
            return self.literal(arg);
        }
        let read = (arg.kind() == "template_string")
            .then(|| self.template(arg))
            .flatten();
        if read.is_none() {
            let written = self.of(arg).to_owned();
            self.unreadable.get_or_insert((callee, written));
        }
        read
    }

    /// Whether the statement is `import type …` or `export type … from`.
    fn type_only(node: Node<'_>) -> bool {
        let mut cursor = node.walk();
        node.children(&mut cursor)
            .any(|c| !c.is_named() && c.kind() == "type")
    }

    /// Whether `node` stands in a type: under a type context, or the type an `as` or `satisfies` names. A checker
    /// resolves what it names; the runtime never loads it.
    fn in_type(node: Node<'_>) -> bool {
        let mut child = node;
        while let Some(parent) = child.parent() {
            let named_type = matches!(parent.kind(), "as_expression" | "satisfies_expression")
                && parent.named_child(0) != Some(child);
            if named_type || TYPE_CONTEXTS.contains(&parent.kind()) {
                return true;
            }
            child = parent;
        }
        false
    }

    pub(super) fn visit(&mut self, root: Node<'_>) {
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
                // TypeScript's `import x = require('…')` holds its source in a clause.
                let source = node.child_by_field_name("source").or_else(|| {
                    let mut cursor = node.walk();
                    node.named_children(&mut cursor)
                        .find(|c| c.kind() == "import_require_clause")?
                        .child_by_field_name("source")
                });
                if let Some(source) = source
                    && !Self::type_only(node)
                    && let Some(spec) = self.literal(source)
                {
                    let import = self.import(spec, true);
                    self.statics.push(import);
                }
            }
            "call_expression" => self.dynamic(node),
            "comment" => self.commented(node),
            _ => {}
        }
    }

    /// The `import()`s a comment names, each type-only.
    fn commented(&mut self, node: Node<'_>) {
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
        for (at, spec) in found {
            if spec.contains('\\') {
                self.escaped.get_or_insert(spec);
            } else {
                self.dynamics.push((at, self.import(spec, false)));
            }
        }
    }

    /// `import(<specifier>)`, `import(<specifier>, <options>)` or `require(<specifier>)`, comments aside: a string or a
    /// plain template first. A `require()` is always a load; another function named so would be read as it.
    fn dynamic(&mut self, node: Node<'_>) {
        let Some(callee) = node.child_by_field_name("function") else {
            return;
        };
        let Some(args) = node.child_by_field_name("arguments") else {
            return;
        };
        let (name, most) = match callee.kind() {
            "import" => ("import", 2),
            "identifier" if self.of(callee) == "require" => ("require", 1),
            _ => return,
        };
        let mut cursor = args.walk();
        let given: Vec<Node<'_>> = args
            .named_children(&mut cursor)
            .filter(|a| a.kind() != "comment")
            .collect();
        if !(1..=most).contains(&given.len()) {
            return;
        }
        if let Some(spec) = given.first().and_then(|a| self.specifier(name, *a)) {
            let value = name == "require" || !Self::in_type(node);
            let import = self.import(spec, value);
            self.dynamics.push((node.start_byte(), import));
        }
    }
}
