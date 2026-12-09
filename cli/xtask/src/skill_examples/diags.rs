//! What cargo's JSON messages say of the test targets: each one's errors, the ones checked clean, and an error
//! anywhere else.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// One error the compiler gave a target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    pub code: Option<String>,
    pub message: String,
    /// The target line (0-based) it stands at, its macro expansions followed back to the target.
    pub line: Option<usize>,
    /// Its help says a trait that has the method is not in scope: a missing `use`.
    pub trait_scope: bool,
}

/// What the compiler said: each target's errors, the targets it checked clean, and what kept it from the targets.
#[derive(Debug, Default)]
pub struct Checked {
    /// The crates the example crate links — its dependencies, `std`, `core`, `alloc`: a name missing inside one of
    /// them is no fragment's gap but the example's error.
    pub roots: BTreeSet<String>,
    pub errors: BTreeMap<String, Vec<Diag>>,
    pub clean: BTreeSet<String>,
    pub broken: Vec<String>,
}

/// The value at the JSON pointer `path` in `v`, null when there is none.
fn at<'a>(v: &'a Value, path: &str) -> &'a Value {
    v.pointer(path).unwrap_or(&Value::Null)
}

/// The line in `file` a span stands at, following its macro expansion back to a call site there; `None` when the
/// expansions run out first.
fn line_in(span: &Value, file: &str) -> Option<usize> {
    if span.is_null() {
        return None;
    }
    if at(span, "/file_name").as_str() == Some(file) {
        let line = at(span, "/line_start").as_u64()?;
        return usize::try_from(line).ok()?.checked_sub(1);
    }
    line_in(at(span, "/expansion/span"), file)
}

fn diag(message: &Value, file: &str) -> Diag {
    let spans = at(message, "/spans")
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let primary = spans
        .iter()
        .find(|s| at(s, "/is_primary").as_bool() == Some(true));
    let children = at(message, "/children")
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    Diag {
        code: at(message, "/code/code").as_str().map(str::to_owned),
        message: at(message, "/message")
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        line: primary.and_then(|s| line_in(s, file)),
        trait_scope: children.iter().any(|c| {
            at(c, "/message")
                .as_str()
                .is_some_and(|m| m.contains("if the trait is in scope"))
        }),
    }
}

/// Reads cargo's JSON messages: an error in a test target is that target's, a test target built is clean, an error
/// anywhere else (a dependency, the manifest) keeps the check from its targets.
pub fn read(stdout: &str) -> Checked {
    let mut out = Checked::default();
    for msg in stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let ours = at(&msg, "/target/kind")
            .as_array()
            .is_some_and(|k| k.iter().any(|k| k == "test"));
        let name = at(&msg, "/target/name")
            .as_str()
            .unwrap_or_default()
            .to_owned();
        match at(&msg, "/reason").as_str() {
            Some("compiler-artifact") if ours => {
                out.clean.insert(name);
            }
            Some("compiler-message") if at(&msg, "/message/level") == "error" => {
                let message = at(&msg, "/message");
                if ours {
                    let file = format!("tests/{name}.rs");
                    out.errors
                        .entry(name)
                        .or_default()
                        .push(diag(message, &file));
                } else {
                    out.broken.push(
                        at(message, "/rendered")
                            .as_str()
                            .unwrap_or_default()
                            .to_owned(),
                    );
                }
            }
            _ => {}
        }
    }
    out
}
