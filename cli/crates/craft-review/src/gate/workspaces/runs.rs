//! The clippy runs a set of packages makes by workspace, shared by a review's change
//! ([`super::by_workspace`]) and a whole scope ([`super::super::whole_rust::grouped`]): each
//! package's workspace root, cargo's member list of the roots asked for, read once each, and the
//! runs — a listed member in its workspace's one run, naming it (`-p`) or over the whole workspace
//! (`--workspace`), any other package alone.

use super::super::check::Cx;
use super::super::clippy::Package;
use super::super::devshell::Shell;
use super::super::whole_rust::meta::{Member, NoList, members, root_of, same, virtual_root};

/// Each root asked for and cargo's member list of it, or why there is none.
pub(in crate::gate) type Listed = Vec<(String, Result<Vec<Member>, NoList>)>;

/// The workspace root of each of `own`, and the member list of each root `wanted` names, read once.
pub(in crate::gate) fn lists(
    cx: &Cx<'_>,
    own: &[Package],
    shell: Shell,
    wanted: impl Fn(&str, &[Option<String>]) -> bool,
) -> (Vec<Option<String>>, Listed) {
    let roots: Vec<Option<String>> = own.iter().map(|p| root_of(cx.top, &p.manifest)).collect();
    let mut read: Listed = Vec::new();
    for root in roots.iter().flatten() {
        if read.iter().any(|(r, _)| r == root) || !wanted(root, &roots) {
            continue;
        }
        read.push((root.clone(), members(cx, root, shell)));
    }
    (roots, read)
}

/// `own`, each with its root in `roots`, as runs: a member of a workspace `read` lists — or that
/// workspace's changed virtual root — in the workspace's one run, over the whole workspace when
/// `whole` says so of its root; a package of a workspace with no list alone when `alone`, else in
/// no run; any other package alone.
pub(in crate::gate) fn runs(
    cx: &Cx<'_>,
    (own, roots, read): (Vec<Package>, Vec<Option<String>>, &Listed),
    whole: impl Fn(&str) -> bool,
    alone: bool,
) -> Vec<Package> {
    let mut runs: Vec<Package> = Vec::new();
    for (p, root) in own.into_iter().zip(roots) {
        let listed = root.and_then(|r| read.iter().find(|(x, _)| *x == r));
        let (root, of) = match listed {
            Some((root, Ok(of))) => (root, of),
            Some((_, Err(_))) => {
                if alone {
                    runs.push(p);
                }
                continue;
            }
            None => {
                runs.push(p);
                continue;
            }
        };
        let member = of.iter().find(|m| same(&m.manifest, &p.manifest));
        let is_root = same(&p.manifest, root) && virtual_root(cx.top, root);
        match member {
            _ if whole(root) && (member.is_some() || is_root) => over_all(&mut runs, root, of),
            Some(m) => named(&mut runs, root, m),
            None => runs.push(p),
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
fn over_all(runs: &mut Vec<Package>, root: &str, of: &[Member]) {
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

/// Puts `member` in the run naming the members of the workspace at `root`, opening it. A
/// workspace linted whole takes no named run: [`runs`] asks `whole` of its root alone.
fn named(runs: &mut Vec<Package>, root: &str, member: &Member) {
    match run_of(runs, root) {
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
