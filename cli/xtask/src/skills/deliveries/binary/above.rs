//! What stands above an item of Rust code and is printed: the strings in its attributes (`#[error("…")]`,
//! `#[arg(help = "…")]`), and, on a type clap derives and on its fields and variants, the doc comment clap prints as
//! help. Any other comment and doc comment is not printed.

use std::sync::LazyLock;

use regex::Regex;
use tree_sitter::Node;

use super::{compact, strings, test_only};

/// A derive, spaces removed, of one of clap's macros, by its name or its path (`clap::Args`).
static CLAP: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bderive\([^)]*\b(?:Parser|Args|Subcommand|ValueEnum)\b").ok());

/// The attributes and doc comments read so far above the next item, which alone tells whether they are printed: a
/// test-only one takes them with it.
#[derive(Default)]
pub struct Above {
    pub test_only: bool,
    /// Whether clap derives the item.
    pub clap: bool,
    strings: Vec<String>,
    doc: Vec<String>,
}

impl Above {
    /// Takes in one `attribute_item`: every string it holds, whatever the attribute, `#[doc = "…"]` as a doc comment.
    pub fn attribute(&mut self, node: Node<'_>, src: &str) {
        let attr = compact(src.get(node.byte_range()).unwrap_or_default());
        self.test_only |= test_only(&attr);
        self.clap |= CLAP.as_ref().is_some_and(|re| re.is_match(&attr));
        let to = if attr.starts_with("#[doc") {
            &mut self.doc
        } else {
            &mut self.strings
        };
        strings(node, src, false, to);
    }

    /// Takes in one comment: the lines of an outer doc comment, without the ` * ` a block's begin with.
    pub fn comment(&mut self, node: Node<'_>, src: &str) {
        if node.child_by_field_name("outer").is_none() {
            return;
        }
        let doc = node.child_by_field_name("doc");
        let text = doc.and_then(|d| src.get(d.byte_range()));
        let block = node.kind() == "block_comment";
        let lines = text.unwrap_or_default().lines().map(str::trim);
        self.doc.extend(
            lines
                .map(|l| if block { l.trim_start_matches('*') } else { l })
                .map(|l| l.trim_start().to_owned()),
        );
    }

    /// The texts printed: the attributes' strings, and with `help` the doc comment, its lines joined as clap joins them.
    pub fn printed(self, help: bool) -> impl Iterator<Item = String> {
        let doc = (help && !self.doc.is_empty()).then(|| self.doc.join(" "));
        self.strings.into_iter().chain(doc)
    }
}
