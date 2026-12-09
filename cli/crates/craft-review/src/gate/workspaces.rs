//! A review's changed packages by workspace (realm @nick/craft, node #898): the gate's runs share
//! one time budget, and a run per changed crate — twice, with the pedantic pass — spent it on a
//! busy machine before the last ones could start. The changed members of one workspace go to one
//! clippy run naming each (`-p`), or linting the whole workspace (`--workspace`) when the change
//! touches its virtual root, alone or beside them, whose own run lints them all; which packages a
//! workspace holds is cargo's to say (`cargo metadata --no-deps`). A workspace holding one changed
//! package that is not its virtual root keeps that package's own run and costs no metadata call;
//! one whose members cargo could not list keeps a run per package, named. At most [`RUNS_MAX`] runs lint a change, the packages of the rest named.

use super::check::{Acc, Cx};
use super::clippy::Package;
use super::devshell::Shell;
use super::whole_rust::meta::{Member, members, root_of, same, virtual_root};
use super::whole_rust::unlinted::held_by;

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
    let roots: Vec<Option<String>> = own.iter().map(|p| root_of(cx.top, &p.manifest)).collect();
    // A changed virtual root is linted as its whole workspace, which takes cargo's member list.
    let changed_root =
        |root: &str| virtual_root(cx.top, root) && own.iter().any(|p| same(&p.manifest, root));
    let mut read: Vec<(String, Result<Vec<Member>, &'static str>)> = Vec::new();
    for root in roots.iter().flatten() {
        let wanted = held_by(&roots, root) >= 2 || changed_root(root);
        if !wanted || read.iter().any(|(r, _)| r == root) {
            continue;
        }
        let got = members(cx, root, shell);
        if let Err(why) = &got {
            acc.notes.push(format!(
                "`cargo metadata --manifest-path {root}` {why}: which packages its workspace holds is unknown, so each changed package of it is linted by its own manifest"
            ));
        }
        read.push((root.clone(), got));
    }
    let mut runs: Vec<Package> = Vec::new();
    for (p, root) in own.into_iter().zip(roots) {
        let listed = root.and_then(|r| read.iter().find(|(x, _)| *x == r));
        let Some((root, Ok(of))) = listed else {
            runs.push(p);
            continue;
        };
        if same(&p.manifest, root) && virtual_root(cx.top, root) {
            whole(&mut runs, root, of);
        } else if let Some(m) = of.iter().find(|m| same(&m.manifest, &p.manifest)) {
            named(&mut runs, root, m);
        } else {
            runs.push(p);
        }
    }
    runs
}

/// The run over the workspace at `root` already among `runs`.
fn run_of<'a>(runs: &'a mut [Package], root: &str) -> Option<&'a mut Package> {
    runs.iter_mut()
        .find(|r| same(&r.manifest, root) && (r.workspace || !r.names.is_empty()))
}

/// Makes the run over the workspace at `root` lint all its members `of`.
fn whole(runs: &mut Vec<Package>, root: &str, of: &[Member]) {
    let all: Vec<String> = of.iter().map(|m| m.manifest.clone()).collect();
    match run_of(runs, root) {
        Some(r) => {
            r.names.clear();
            r.workspace = true;
            r.selects = all;
        }
        None => runs.push(Package {
            manifest: root.to_owned(),
            names: Vec::new(),
            workspace: true,
            selects: all,
        }),
    }
}

/// Puts `member` in the run over the workspace at `root`, opening it; one over the whole
/// workspace already lints it.
fn named(runs: &mut Vec<Package>, root: &str, member: &Member) {
    match run_of(runs, root) {
        Some(r) if r.workspace => {}
        Some(r) => {
            r.names.push(member.name.clone());
            r.selects.push(member.manifest.clone());
        }
        None => runs.push(Package {
            manifest: root.to_owned(),
            names: vec![member.name.clone()],
            workspace: false,
            selects: vec![member.manifest.clone()],
        }),
    }
}

/// Keeps the first [`RUNS_MAX`] of a change's `runs`, naming the packages of the rest.
pub(super) fn capped(acc: &mut Acc, runs: &mut Vec<Package>) {
    let Some(cut) = runs.get(RUNS_MAX..) else {
        return;
    };
    if cut.is_empty() {
        return;
    }
    let rest: Vec<&str> = cut
        .iter()
        .flat_map(|r| r.selects.iter().map(String::as_str))
        .collect();
    let total: usize = runs.iter().map(|r| r.selects.len()).sum();
    acc.notes.push(format!(
        "clippy ran on the first {} of {total} changed packages; not on: {}",
        total - rest.len(),
        rest.join(", ")
    ));
    runs.truncate(RUNS_MAX);
}
