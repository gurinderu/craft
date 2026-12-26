//! A review's changed packages by workspace (realm @nick/craft, node #898): the gate's runs share
//! one time budget, and a run per changed crate — twice, with the pedantic pass — spent it on a
//! busy machine before the last ones could start. The changed members of one workspace go to one
//! clippy run naming each (`-p`), or linting the whole workspace (`--workspace`) when the change
//! touches its virtual root, alone or beside them, whose own run lints them all; which packages a
//! workspace holds is cargo's to say (`cargo metadata --no-deps`). A workspace holding one changed
//! package that is not its virtual root keeps that package's own run and costs no metadata call;
//! one whose members cargo could not list keeps a run per package, named. At most [`RUNS_MAX`] runs lint a change; the packages of the rest are named and leave the track unknown.

use super::check::{Acc, Cx};
use super::clippy::{PEDANTIC_PASS, PLAIN_PASS, Package};
use super::devshell::Shell;
use super::whole_rust::meta::{same, virtual_root};
use super::whole_rust::unlinted::{held_by, named};

pub(super) mod runs;

/// At most this many clippy runs lint a review's change; the packages of the rest are named.
const RUNS_MAX: usize = 6;

/// `own`, the change's packages each by its own manifest, as runs: those of a workspace holding
/// more than one of them in one run over its root. A run scoped to one package by name stays.
pub(super) fn by_workspace(
    cx: &Cx<'_>,
    acc: &mut Acc,
    own: Vec<Package>,
    shell: Shell,
) -> Vec<Package> {
    if own.iter().any(|p| !p.names.is_empty()) {
        return own;
    }
    // A changed virtual root is linted as its whole workspace, which takes cargo's member list.
    let changed_root =
        |root: &str| virtual_root(cx.top, root) && own.iter().any(|p| same(&p.manifest, root));
    let (roots, read) = runs::lists(cx, &own, shell, |root, roots| {
        held_by(roots, root) >= 2 || changed_root(root)
    });
    for (root, got) in &read {
        if let Err(err) = got {
            acc.notes.push(format!(
                "`cargo metadata --manifest-path {root}` {}: which packages its workspace holds is unknown, so each changed package of it is linted by its own manifest",
                err.why
            ));
        }
    }
    let whole: Vec<String> = read
        .iter()
        .map(|(root, _)| root.clone())
        .filter(|root| changed_root(root))
        .collect();
    runs::runs(
        cx,
        (own, roots, &read),
        |root| whole.iter().any(|w| w == root),
        true,
    )
}

/// Keeps the first [`RUNS_MAX`] of a change's `runs`, naming the packages of the rest, which it
/// returns: no lint run covers them, so both clippy passes are left unfinished.
pub(super) fn capped(acc: &mut Acc, runs: &mut Vec<Package>) -> Vec<String> {
    let Some(cut) = runs.get(RUNS_MAX..) else {
        return Vec::new();
    };
    if cut.is_empty() {
        return Vec::new();
    }
    let rest: Vec<String> = cut.iter().flat_map(|r| r.selects.iter().cloned()).collect();
    let total: usize = runs.iter().map(|r| r.selects.len()).sum();
    acc.notes.push(format!(
        "clippy's runs were given {} of the {total} packages to lint, the {RUNS_MAX} runs a change's gate makes; not on: {}",
        total - rest.len(),
        rest.join(", ")
    ));
    acc.left_unfinished(PLAIN_PASS);
    acc.left_unfinished(PEDANTIC_PASS);
    runs.truncate(RUNS_MAX);
    rest
}

/// Leaves the track unknown for the packages [`capped`] cut, named (realm @nick/craft, node
/// #910): a package no lint run covered is never judged clean.
pub(super) fn uncovered(acc: &mut Acc, cut: &[String]) {
    if cut.is_empty() {
        return;
    }
    acc.parts.push(format!(
        "clippy: {} package(s) past the {RUNS_MAX} runs, not linted",
        cut.len()
    ));
    acc.no_answer(
        "clippy",
        &format!(
            "did not lint {}: past the {RUNS_MAX} runs a change's gate makes",
            named(cut)
        ),
    );
}
