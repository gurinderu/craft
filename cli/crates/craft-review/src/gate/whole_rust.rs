//! The Rust gate over a whole scope ([`super::run_whole`]): every package holding an audited file is
//! linted, none left out by the cap a review's change takes. The packages of one workspace go to one
//! clippy run, which names each (`-p`), or lints the whole workspace (`--workspace`) when the audit
//! is of the whole project and the top level is the workspace's root; a package of no workspace is
//! linted by its own manifest. clippy reports every package it checked by its manifest, fresh or
//! not, so a package none of its runs reported on — excluded from its workspace, cut by the budget,
//! a run that died before it — was not linted, and the track is unknown, naming it, never a pass.

use std::path::Path;

use super::check::{Acc, Cx};
use super::clippy::Package;
use super::rust::{manifests, scoped};

/// The manifest of the workspace a package's `manifest` belongs to, and the package's name: its own
/// when it declares `[workspace]`, else the nearest one above it below the top that does; `None`
/// for a package of no workspace, or one whose manifest names no package.
fn member_of(top: &Path, manifest: &str) -> Option<(String, String)> {
    let name = table(&top.join(manifest))?
        .get("package")?
        .get("name")?
        .as_str()?
        .to_owned();
    let dir = top.join(manifest);
    let root = dir
        .ancestors()
        .skip(1)
        .take_while(|d| d.starts_with(top))
        .map(|d| d.join("Cargo.toml"))
        .find(|m| table(m).is_some_and(|t| t.contains_key("workspace")))?;
    let root = root.strip_prefix(top).ok()?.display().to_string();
    Some((root, name))
}

/// Whether `manifest` is a workspace's virtual root: a `[workspace]` with no `[package]`.
fn virtual_root(top: &Path, manifest: &str) -> bool {
    table(&top.join(manifest))
        .is_some_and(|t| t.contains_key("workspace") && !t.contains_key("package"))
}

/// The TOML table of the manifest at `path`; `None` when it cannot be read as one.
fn table(path: &Path) -> Option<toml::Table> {
    toml::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// The clippy runs that lint every package holding one of `cx`'s files: the one package of the
/// directory it is scoped to, else one run per workspace — over the whole of it for a whole
/// project's top-level workspace (`project`) — and one per package of no workspace.
pub(super) fn packages(cx: &Cx<'_>, project: bool) -> Vec<Package> {
    if let Some(p) = cx.scope.and_then(|s| scoped(cx.top, s)) {
        return vec![p];
    }
    let mut runs: Vec<Package> = Vec::new();
    for m in manifests(cx) {
        // A workspace's virtual root holds no package of its own to lint.
        if virtual_root(cx.top, &m) {
            continue;
        }
        let Some((root, name)) = member_of(cx.top, &m) else {
            runs.push(Package::one(m, None));
            continue;
        };
        let whole = project && root == "Cargo.toml";
        match runs
            .iter_mut()
            .find(|r| r.manifest == root && r.workspace == whole)
        {
            Some(r) if !whole => r.names.push(name),
            Some(_) => {}
            None => runs.push(Package {
                manifest: root,
                names: if whole { Vec::new() } else { vec![name] },
                workspace: whole,
            }),
        }
    }
    runs
}

/// Names each package holding one of `cx`'s files that no clippy run reported on as not linted, which
/// leaves the track unknown (realm @nick/craft, node #743). A workspace's virtual root has nothing
/// of its own to lint.
pub(super) fn unlinted(cx: &Cx<'_>, acc: &mut Acc) {
    // cargo names a manifest by its absolute path, from the top as it is or as it resolves.
    let tops = [
        cx.top.to_path_buf(),
        cx.top.canonicalize().unwrap_or_default(),
    ];
    let seen = |m: &str| {
        acc.linted.iter().any(|l| {
            tops.iter().any(|t| {
                Path::new(l)
                    .strip_prefix(t)
                    .is_ok_and(|r| r == Path::new(m))
            })
        })
    };
    let left: Vec<String> = manifests(cx)
        .into_iter()
        .filter(|m| !virtual_root(cx.top, m) && !seen(m))
        .collect();
    if left.is_empty() {
        return;
    }
    acc.parts
        .push(format!("clippy: {} package(s) not linted", left.len()));
    acc.no_answer("clippy", &format!("did not lint {}", left.join(", ")));
}
