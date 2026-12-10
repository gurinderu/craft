//! Which blocks are checked, and how: the skips, each with its reason, and the anti-pattern sections taken out.
//!
//! The skills mark a bad example two ways, and these are the marks read: a whole-line comment opening a section
//! (`// Bad — …`, up to a `// Good — …` or `// Fix …` comment or the block's end), and a trailing `// ✗` (or `❌`) on
//! the line that is wrong. A bad section is blanked and the rest checked; a block still holding a line marked ✗ shows
//! the wrong and the right side by side, and is skipped whole.

use super::extract::Block;
use super::left_out::left_out;
use super::roles::parse;
use super::text::{code_lines, line_comment};

/// What a block expects of the compiler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    /// It compiles.
    Compiles,
    /// `rust,compile_fail`: it fails with a real error, one of these codes when the fence names any.
    Fails(Vec<String>),
}

/// A block made ready: skipped with its reason, or its lines to check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prepared {
    Skip(String),
    Check { lines: Vec<String>, expect: Expect },
}

const BAD: &[&str] = &["Bad", "BAD", "Wrong", "WRONG", "Don't", "❌", "✗"];
const GOOD: &[&str] = &["Good", "GOOD", "Fix", "Better", "✓", "✅"];
const MARKS: &[char] = &['✗', '❌'];

/// Whether `text` starts with one of `words` as a whole word.
fn opens_with(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        text.strip_prefix(w)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()))
    })
}

/// The lines with every bad section blanked.
fn without_bad_sections(body: &[String]) -> Vec<String> {
    let mut bad = false;
    body.iter()
        .map(|line| {
            if let Some(comment) = line_comment(line) {
                if opens_with(comment, BAD) {
                    bad = true;
                } else if opens_with(comment, GOOD) {
                    bad = false;
                }
            }
            if bad { String::new() } else { line.clone() }
        })
        .collect()
}

/// Why the code of a block is skipped whatever its marks, if it is.
fn skip_for_code(code: &str) -> Option<String> {
    if code.contains("#![feature") {
        return Some("a nightly `#![feature]`".to_owned());
    }
    if code.contains("#![no_std]") || code.contains("#![no_main]") {
        return Some("a `no_std`/`no_main` crate, for a bare-metal target".to_owned());
    }
    if code.contains("proc_macro") || code.contains("syn::") || code.contains("quote!") {
        return Some("a proc-macro crate's code".to_owned());
    }
    if let Some((name, why)) = left_out(code) {
        return Some(format!(
            "needs crate `{name}`, left out of the example crate: {why}"
        ));
    }
    (code.contains("...") || code.contains('…')).then(|| "bare `...` pseudocode".to_owned())
}

/// Whether the lines are a match's arms cut out of it: not Rust as they stand, Rust inside a `match`.
fn match_arms(lines: &[String]) -> bool {
    let src = lines.join("\n");
    let fails = |s: &str| parse(s).is_none_or(|t| t.root_node().has_error());
    fails(&src) && !fails(&format!("fn f() {{ match x {{\n{src}\n}} }}"))
}

/// What the fence asks.
fn expect(attrs: &[String]) -> Result<Expect, String> {
    if attrs.iter().any(|a| a == "ignore") {
        return Err("fenced `ignore`".to_owned());
    }
    Ok(if attrs.iter().any(|a| a == "compile_fail") {
        Expect::Fails(attrs.iter().filter(|a| is_code(a)).cloned().collect())
    } else {
        Expect::Compiles
    })
}

/// Whether `word` is an error code, `E` and four digits.
pub fn is_code(word: &str) -> bool {
    word.len() == 5 && word.starts_with('E') && word.chars().skip(1).all(|c| c.is_ascii_digit())
}

/// The block made ready to check, or why it is skipped.
pub fn prepare(block: &Block) -> Prepared {
    let expect = match expect(&block.attrs) {
        Ok(e) => e,
        Err(why) => return Prepared::Skip(why),
    };
    let lines = if expect == Expect::Compiles {
        without_bad_sections(&block.body)
    } else {
        block.body.clone()
    };
    let code = code_lines(&lines);
    if let Some(why) = skip_for_code(&code.join("\n")) {
        return Prepared::Skip(why);
    }
    if match_arms(&lines) {
        return Prepared::Skip(
            "a match's arms cut out of it, neither statement nor item".to_owned(),
        );
    }
    if code.iter().all(|c| c.trim().is_empty()) {
        return Prepared::Skip(
            "nothing left to check: all of it comments or under a `// Bad` comment".to_owned(),
        );
    }
    let marked = lines
        .iter()
        .zip(&code)
        .any(|(l, c)| !c.trim().is_empty() && l.contains(MARKS));
    if expect == Expect::Compiles && marked {
        return Prepared::Skip("an anti-pattern: a line marked ✗ beside the right one".to_owned());
    }
    Prepared::Check { lines, expect }
}
