//! A name error that is the example's: the name is missing from a crate the example crate links.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use super::diags::Diag;

/// The crate a name error says the name is missing from: "in `tokio`", "in crate `serde`", "in module
/// `tokio::sync`", "unresolved import `axum::foo`" — the path's first segment.
static MISSING_FROM: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?:\bin (?:crate |module )?|unresolved imports? )`(?:::)?([A-Za-z_][A-Za-z0-9_]*)")
        .ok()
});

/// Each path a message quotes, by its first segment: every one an "unresolved imports" message lists.
static QUOTED_PATH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"`(?:::)?([A-Za-z_][A-Za-z0-9_]*)").ok());

/// The first name a message quotes: the one it cannot find.
static QUOTED: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"`([A-Za-z_][A-Za-z0-9_]*)`").ok());

/// Whether `d`, a name error, is a name missing from a crate the example crate links — an API that is not there, not
/// a name the block leans on: the message says so ("in crate `serde_json`", "unresolved import `std::x`"), or, when
/// it names only the last module ("in `sync`"), the line spells the path from such a crate to the missing name.
pub fn missing_from_a_root(d: &Diag, line: &str, roots: &BTreeSet<String>) -> bool {
    let names_a_root = |re: &Regex| {
        re.captures_iter(&d.message)
            .filter_map(|c| c.get(1))
            .any(|m| roots.contains(m.as_str()))
    };
    let imports = d.message.starts_with("unresolved imports ");
    let said = MISSING_FROM.as_ref().is_some_and(names_a_root)
        || (imports && QUOTED_PATH.as_ref().is_some_and(names_a_root));
    let name = QUOTED
        .as_ref()
        .and_then(|re| re.captures(&d.message)?.get(1));
    let spelt = name.is_some_and(|name| {
        let path = format!(
            r"\b([A-Za-z_][A-Za-z0-9_]*)(?:::[A-Za-z_][A-Za-z0-9_]*)*::{}\b",
            name.as_str()
        );
        Regex::new(&path).is_ok_and(|re| {
            re.captures_iter(line)
                .filter_map(|c| c.get(1))
                .any(|m| roots.contains(m.as_str()))
        })
    });
    said || spelt
}
