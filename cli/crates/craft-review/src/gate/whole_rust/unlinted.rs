//! What a whole scope's Rust gate did not lint, and why: a package no run selecting it finished
//! clean, named — the first few, the rest counted —, and the bound on linting package by package
//! the packages of workspaces cargo gave no member list of, which spends the gate's time budget.

use super::super::check::{Acc, Cx};
use super::super::rust::manifests;
use super::meta::{same, virtual_root};

/// At most this many packages of the run's workspaces whose members cargo could not list — all of
/// them together — are linted one by one, the cap a review's change takes ([`super::super::workspaces`]);
/// past it none is, and the first [`NAMED_MAX`] are named, the rest counted.
pub(in crate::gate) const ONE_BY_ONE_MAX: usize = 6;

/// At most this many packages not linted are named; the rest are counted.
const NAMED_MAX: usize = 5;

/// How many of the packages whose workspaces are `roots` the workspace `root` holds.
pub(in crate::gate) fn held_by(roots: &[Option<String>], root: &str) -> usize {
    roots.iter().filter(|r| r.as_deref() == Some(root)).count()
}

/// Notes why cargo gave no member list of the workspace at `root`, which holds `held` of the run's
/// packages, and what follows from the `unread` packages of all such workspaces: each linted by its
/// own manifest, or past [`ONE_BY_ONE_MAX`] none of them.
pub(in crate::gate) fn unlisted(
    acc: &mut Acc,
    (root, why): (&str, &str),
    held: usize,
    unread: usize,
) {
    let then = if unread <= ONE_BY_ONE_MAX {
        "so each of them is linted by its own manifest".to_owned()
    } else {
        format!(
            "and with the other workspaces cargo gave no member list of its {held} package(s) make {unread}, past the {ONE_BY_ONE_MAX} the gate lints one by one, so none of them was linted"
        )
    };
    acc.notes.push(format!(
        "`cargo metadata --manifest-path {root}` {why}: which packages its workspace holds is unknown, {then}"
    ));
}

/// Names each package holding one of `cx`'s files that no clippy run selecting it finished clean
/// as not linted, which leaves the track unknown (realm @nick/craft, node #743). A workspace's
/// virtual root has nothing of its own to lint.
pub(in crate::gate) fn unlinted(cx: &Cx<'_>, acc: &mut Acc) {
    let left: Vec<String> = manifests(cx)
        .into_iter()
        .filter(|m| !virtual_root(cx.top, m) && !acc.linted.iter().any(|l| same(l, m)))
        .collect();
    if left.is_empty() {
        return;
    }
    acc.parts
        .push(format!("clippy: {} package(s) not linted", left.len()));
    acc.no_answer("clippy", &format!("did not lint {}", named(&left)));
}

/// The first [`NAMED_MAX`] of `left`, then how many more there are.
pub(in crate::gate) fn named(left: &[String]) -> String {
    let shown: Vec<&str> = left.iter().take(NAMED_MAX).map(String::as_str).collect();
    let more = left.len().saturating_sub(NAMED_MAX);
    if more == 0 {
        shown.join(", ")
    } else {
        format!("{} and {more} more", shown.join(", "))
    }
}
