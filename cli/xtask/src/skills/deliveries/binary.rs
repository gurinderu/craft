//! The strings of the binary's non-test code: every string literal, one inside an attribute included, and every doc
//! comment clap prints as help ([`above`]), in each crate's `src/` under `cli/bin` and `cli/crates`, outside a file a
//! `#[cfg(test)]` module declaration brings in (and its module's own files) and outside an item under `#[cfg(test)]`.
//! Any other comment and rustdoc is not read: it may name what was retired. Module declarations are read at a file's top level only, unindented as rustfmt writes
//! them: one inside an inline module block is not read, so a test file it brings in is read as non-test code — a
//! stricter check, never a looser one.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use tree_sitter::{Node, Parser, Tree};

use super::named::may_reference;

mod above;
mod modules;
mod unescape;
use above::Above;
use modules::{test_files, under_any};

/// The workspace directories whose crates make up the binary.
pub const ROOTS: [&str; 2] = ["cli/bin", "cli/crates"];

/// A `cfg` attribute, spaces removed, with what it holds.
static CFG: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^#!?\[cfg\((.*)\)\]$").ok());

/// One decoded string literal or help text, with the file it is in, relative to the checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Literal {
    pub file: String,
    pub text: String,
}

/// Whether the attribute `attr` compiles what it stands on only in a test build: `cfg(test)`, or `cfg(all(…))` with
/// `test` among its own terms.
pub fn test_only(attr: &str) -> bool {
    let attr = compact(attr);
    let Some(pred) = CFG.as_ref().and_then(|re| re.captures(&attr)) else {
        return false;
    };
    let pred = pred.get(1).map_or("", |m| m.as_str());
    pred == "test"
        || pred
            .strip_prefix("all(")
            .and_then(|rest| rest.strip_suffix(')'))
            .is_some_and(|terms| top_level(terms).any(|t| t == "test"))
}

/// `attr` with its spaces removed.
fn compact(attr: &str) -> String {
    attr.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The comma-separated terms of `terms` outside any parenthesis.
fn top_level(terms: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0_i32;
    terms.split(move |c: char| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        c == ',' && depth == 0
    })
}

/// Every string literal and help text of the binary's non-test code that may name a skill ([`may_reference`]), by file and
/// in source order.
pub fn literals(root: &Path, skills: &[String]) -> Result<Vec<Literal>, String> {
    // A root spelled with `..` would never equal a declaration's target, which `normal` resolves.
    let root = &root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let files = sources(root)?;
    let texts: Vec<(PathBuf, String)> = files
        .into_iter()
        .map(|f| {
            fs::read_to_string(&f)
                .map(|t| (f.clone(), t))
                .map_err(|e| format!("{}: {e}", f.display()))
        })
        .collect::<Result<_, _>>()?;
    let only_tests = test_files(&texts);
    let mut out = Vec::new();
    for (file, text) in &texts {
        if under_any(file, &only_tests) {
            continue;
        }
        let rel = file
            .strip_prefix(root)
            .unwrap_or(file)
            .display()
            .to_string();
        let tree = parse(text).ok_or_else(|| format!("{rel}: cannot be parsed"))?;
        let mut found = Vec::new();
        strings(tree.root_node(), text, false, &mut found);
        out.extend(
            found
                .into_iter()
                .filter(|s| may_reference(s, skills))
                .map(|s| Literal {
                    file: rel.clone(),
                    text: s,
                }),
        );
    }
    Ok(out)
}

/// Every `.rs` file of each crate's `src/`, sorted; a root that holds no crate is a misconfiguration, not a pass.
fn sources(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for dir in ROOTS {
        let crates =
            fs::read_dir(root.join(dir)).map_err(|e| format!("{dir}/: cannot be read: {e}"))?;
        let before = out.len();
        for entry in crates {
            let src = entry
                .map_err(|e| format!("{dir}/: {e}"))?
                .path()
                .join("src");
            if src.is_dir() {
                walk(&src, &mut out)?;
            }
        }
        if out.len() == before {
            return Err(format!(
                "{dir}/: no crate sources found — nothing was checked (this is a misconfiguration, not a pass)"
            ));
        }
    }
    out.sort();
    Ok(out)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

fn parse(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;
    // tree-sitter-rust's escape_sequence regex omits `_` inside `\u{...}`; replace `_` with `'0'`
    // in a same-byte-length parse copy so string literals parse cleanly while `strings` still
    // slices and decodes the original `text`.
    let normalized = normalize_unicode_underscores(text);
    parser.parse(&normalized, None)
}

fn normalize_unicode_underscores(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while let Some(rel) = text.get(i..).and_then(|rest| rest.find("\\u{")) {
        let start = i + rel + 3;
        if let Some(head) = text.get(i..start) {
            out.push_str(head);
        }
        let mut j = start;
        while bytes
            .get(j)
            .is_some_and(|b| b.is_ascii_hexdigit() || *b == b'_')
        {
            j += 1;
        }
        if bytes.get(j) == Some(&b'}')
            && let Some(body) = bytes.get(start..j)
        {
            for &b in body {
                out.push(if b == b'_' { '0' } else { char::from(b) });
            }
            i = j;
        } else {
            i = start;
        }
    }
    if let Some(tail) = text.get(i..) {
        out.push_str(tail);
    }
    out
}

/// Every string literal under `node`, with what is printed of the attributes and comments [`Above`] each item — the doc
/// comments too where `help` says `node` is in a type clap derives. An item under a test-only attribute is left out with
/// all of these, and `node`'s whole body when an inner attribute makes it test-only.
fn strings(node: Node<'_>, src: &str, help: bool, out: &mut Vec<String>) {
    let text = |n: Node<'_>| src.get(n.byte_range()).unwrap_or_default();
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
    if children
        .iter()
        .any(|c| c.kind() == "inner_attribute_item" && test_only(text(*c)))
    {
        return;
    }
    let mut above = Above::default();
    for child in children {
        match child.kind() {
            "attribute_item" => above.attribute(child, src),
            "line_comment" | "block_comment" => above.comment(child, src),
            kind => {
                let above = std::mem::take(&mut above);
                if above.test_only {
                    continue;
                }
                let help = help || above.clap;
                out.extend(above.printed(help));
                match kind {
                    "string_literal" => out.push(unescape::quoted(text(child))),
                    "raw_string_literal" => out.push(unescape::raw(text(child))),
                    _ => strings(child, src, help, out),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
