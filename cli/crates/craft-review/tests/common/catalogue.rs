//! The Rust rubric's skill files as the tests of its corrections read them (realm @nick/craft,
//! node #931).
#![expect(
    clippy::panic,
    clippy::indexing_slicing,
    reason = "the helpers are steps of the tests, failing loudly like them"
)]

use std::collections::BTreeMap;
use std::path::Path;

pub fn skill_file(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../skills")
        .join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Each catalogue row of `rel` as its id and the cells after it.
pub fn rows(rel: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for line in skill_file(rel).lines() {
        let cells: Vec<String> = line.split(" | ").map(|c| c.trim().to_owned()).collect();
        let Some(id) = cells.first().and_then(|c| c.strip_prefix("| **")) else {
            continue;
        };
        let id = id.trim_end_matches("**").to_owned();
        assert!(
            out.insert(id.clone(), cells[1..].to_vec()).is_none(),
            "{rel}: {id} twice"
        );
    }
    out
}

/// The footnote `mark` of `rel`, its lines joined into one, so a phrase is found across a wrap.
pub fn footnote(rel: &str, mark: char) -> String {
    let text = skill_file(rel);
    let body = text
        .split(&format!("\n{mark} "))
        .nth(1)
        .unwrap_or_else(|| panic!("{rel} has no footnote {mark}"));
    flat(body.split("\n\n").next().unwrap_or(body))
}

/// `text` with every run of whitespace one space.
pub fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A CON-005 text split at its `Sync` clause: what it says of `unsafe impl Send`, then of
/// `unsafe impl Sync` — so neither borrows the other's condition.
pub fn send_and_sync(text: &str) -> (String, String) {
    let (_, from_send) = text
        .split_once("`unsafe impl Send`")
        .unwrap_or_else(|| panic!("no `unsafe impl Send` clause: {text}"));
    let (send, sync) = from_send
        .split_once("`unsafe impl Sync`")
        .unwrap_or_else(|| panic!("no `unsafe impl Sync` clause after the Send one: {text}"));
    (send.to_owned(), sync.to_owned())
}
