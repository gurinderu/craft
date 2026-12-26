//! The Rust gate over a whole scope ([`super::run_whole`]): every package holding an audited file is
//! linted, none left out by the cap a review's change takes. Which packages one workspace holds is
//! cargo's to say (`cargo metadata --no-deps`, its `members` and `exclude` as cargo reads them): its
//! members go to one clippy run, which names each (`-p`), or lints the whole workspace
//! (`--workspace`) when the audit is of the whole project and the top level is the workspace's
//! root; a package of no workspace and one its workspace does not hold (excluded) is linted by its
//! own manifest, and so are the packages of workspaces whose members cargo could not list, up to a
//! bound on them all ([`unlinted`]). A package counts as linted only when a run that selected it
//! finished clean — never by what clippy built on the way, as a path dependency — and one no such
//! run linted leaves the track unknown, the first few named ([`meta`] reads cargo's list).

use super::check::{Acc, Cx};
use super::clippy::Package;
use super::devshell::Shell;
use super::rust::{manifests, scoped};
use super::workspaces::runs;

pub(super) mod meta;
pub(super) mod unlinted;

use meta::virtual_root;
pub(super) use unlinted::unlinted;
use unlinted::{ONE_BY_ONE_MAX, held_by};

/// One clippy run per package holding one of `cx`'s files, by its own manifest: the one package
/// of the directory the run is scoped to, else each package but a workspace's virtual root.
pub(super) fn own(cx: &Cx<'_>) -> Vec<Package> {
    if let Some(p) = cx.scope.and_then(|s| scoped(cx.top, s)) {
        return vec![p];
    }
    manifests(cx)
        .into_iter()
        .filter(|m| !virtual_root(cx.top, m))
        .map(|m| Package::one(m, None))
        .collect()
}

/// The runs of [`own`] by workspace: cargo's listed members in one run over the root (the whole
/// workspace when `project` and it is the top level's), any other package alone, those of no member
/// list alone only up to [`ONE_BY_ONE_MAX`] in all. A run scoped to one package by name stays.
pub(super) fn grouped(
    cx: &Cx<'_>,
    acc: &mut Acc,
    own: Vec<Package>,
    (project, shell): (bool, Shell),
) -> Vec<Package> {
    if own.iter().any(|p| !p.names.is_empty()) {
        return own;
    }
    let (roots, read) = runs::lists(cx, &own, shell, |_, _| true);
    let listed = |root: &str| read.iter().find(|(r, _)| r == root).map(|(_, got)| got);
    let unread = roots
        .iter()
        .flatten()
        .filter(|r| listed(r).is_some_and(Result::is_err))
        .count();
    let alone = unread <= ONE_BY_ONE_MAX;
    for (root, got) in &read {
        if let Err(err) = got {
            unlinted::unlisted(acc, (root, err.why), held_by(&roots, root), unread);
            if !alone && err.unbuilt {
                acc.unbuilt = true;
            }
        }
    }
    // Past the bound no package of a workspace with no member list is linted: the first five are
    // named, the rest counted.
    let whole = |root: &str| project && root == "Cargo.toml";
    runs::runs(cx, (own, roots, &read), whole, alone)
}
