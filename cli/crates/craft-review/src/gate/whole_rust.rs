//! The Rust gate over a whole scope ([`super::run_whole`]): every package holding an audited file is
//! linted, none left out by the cap a review's change takes. Which packages one workspace holds is
//! cargo's to say (`cargo metadata --no-deps`, its `members` and `exclude` as cargo reads them): its
//! members go to one clippy run, which names each (`-p`), or lints the whole workspace
//! (`--workspace`) when the audit is of the whole project and the top level is the workspace's
//! root; a package of no workspace, one its workspace does not hold (excluded), and every package of
//! a workspace whose members could not be read, is linted by its own manifest. A package counts as
//! linted only when a run that selected it finished clean — never by what clippy built on the way,
//! as a path dependency — and one no such run linted leaves the track unknown, named.

use std::path::Path;

use serde_json::Value;

use super::check::{Acc, Cx};
use super::clippy::Package;
use super::devshell::Shell;
use super::lock::Lockfiles;
use super::runner::Ran;
use super::rust::{manifests, scoped};

/// A member of a workspace as cargo lists it: its manifest, repository-relative, and its name.
struct Member {
    manifest: String,
    name: String,
}

/// The manifest of the workspace above `manifest`, itself included: the nearest `Cargo.toml` below
/// the top that declares `[workspace]`; `None` for none.
fn root_of(top: &Path, manifest: &str) -> Option<String> {
    let root = top
        .join(manifest)
        .ancestors()
        .skip(1)
        .take_while(|d| d.starts_with(top))
        .map(|d| d.join("Cargo.toml"))
        .find(|m| table(m).is_some_and(|t| t.contains_key("workspace")))?;
    Some(root.strip_prefix(top).ok()?.display().to_string())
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

/// At most this many packages of a workspace whose members cargo could not list are linted one by
/// one, the cap a review's change takes ([`super::rust`]); past it none is, and each is named.
const ONE_BY_ONE_MAX: usize = 6;

/// At most this many packages not linted are named; the rest are counted.
const NAMED_MAX: usize = 5;

/// A manifest path with `/` for every separator: git names a path with `/`, a Windows cargo with
/// `\`, and a path built here from both may hold either, so paths are compared in this form.
pub(super) fn slashed(path: &str) -> String {
    path.replace('\\', "/")
}

/// Whether the manifest paths `a` and `b` name the same file, whatever separators each holds.
pub(super) fn same(a: &str, b: &str) -> bool {
    slashed(a) == slashed(b)
}

/// `path`, absolute as cargo prints it, relative to the top, `/`-separated; `None` outside it. The
/// top is git's, symlinks resolved, and cargo runs in it, so both name a file by the same path.
pub(super) fn relative(top: &Path, path: &str) -> Option<String> {
    let top = slashed(&top.display().to_string());
    let path = slashed(path);
    let r = path
        .strip_prefix(top.trim_end_matches('/'))?
        .strip_prefix('/')?;
    Some(r.to_owned())
}

/// The members of the workspace whose root manifest is `root`, as `cargo metadata --no-deps` lists
/// them, run where clippy runs and held to the lockfile as clippy is; why there is no list, when
/// cargo gave none to read.
fn members(cx: &Cx<'_>, root: &str, shell: Shell) -> Result<Vec<Member>, &'static str> {
    let kept = Lockfiles::keep(cx.top, root);
    let mut args = vec![
        "metadata",
        "--no-deps",
        "--format-version",
        "1",
        "--manifest-path",
        root,
    ];
    if cx.locked && kept.held() {
        args.push("--locked");
    }
    let (program, args) = shell.command(&args);
    let ran = cx.runner.run(cx.top, program, &args);
    drop(kept);
    match ran {
        Ran::Exited { ok: true, out, .. } => listed(cx.top, &out).ok_or("printed no member list"),
        Ran::Exited { .. } => Err("failed"),
        Ran::Missing => Err("cargo is not installed"),
        Ran::TimedOut(_) => Err("hit the gate's time budget"),
        Ran::Broken(_) => Err("could not run"),
    }
}

/// The JSON object `cargo metadata` printed in `out`, a flake dev shell's `shellHook` maybe
/// printing to stdout before it: its last line that is one, else what follows the first `{`, else
/// what follows a line that opens one (pretty-printed, after a banner holding a `{` of its own).
pub(super) fn object(out: &str) -> Option<Value> {
    let parse = |s: &str| {
        serde_json::from_str::<Value>(s)
            .ok()
            .filter(Value::is_object)
    };
    if let Some(v) = out.lines().rev().find_map(parse) {
        return Some(v);
    }
    let starts = out
        .match_indices('\n')
        .map(|(i, _)| i + 1)
        .filter(|&i| out.get(i..).is_some_and(|r| r.starts_with('{')));
    out.find('{')
        .into_iter()
        .chain(starts)
        .find_map(|i| parse(out.get(i..)?))
}

/// The workspace members `cargo metadata`'s JSON in `out` lists, by manifest relative to `top`.
fn listed(top: &Path, out: &str) -> Option<Vec<Member>> {
    let v = object(out)?;
    let ids: Vec<&str> = v
        .get("workspace_members")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let found = v.get("packages")?.as_array()?.iter().filter_map(|p| {
        let s = |k: &str| p.get(k).and_then(Value::as_str);
        if !ids.contains(&s("id")?) {
            return None;
        }
        Some(Member {
            manifest: relative(top, s("manifest_path")?)?,
            name: s("name")?.to_owned(),
        })
    });
    Some(found.collect())
}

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

/// The runs of [`own`] gathered by workspace: the members cargo lists for a workspace go to one run
/// over its root — the whole workspace when `project` and it is the top level's —, every other
/// package keeps its own. A run scoped to one package by name stays as it is.
pub(super) fn grouped(
    cx: &Cx<'_>,
    acc: &mut Acc,
    own: Vec<Package>,
    (project, shell): (bool, Shell),
) -> Vec<Package> {
    if own.iter().any(|p| !p.names.is_empty()) {
        return own;
    }
    let roots: Vec<Option<String>> = own.iter().map(|p| root_of(cx.top, &p.manifest)).collect();
    let mut read: Vec<(String, Option<Vec<Member>>)> = Vec::new();
    let mut runs: Vec<Package> = Vec::new();
    for (p, root) in own.into_iter().zip(&roots) {
        let Some(root) = root.clone() else {
            runs.push(p);
            continue;
        };
        let held = held_by(&roots, &root);
        if !read.iter().any(|(r, _)| *r == root) {
            let listed = unlisted(acc, &root, members(cx, &root, shell), held);
            read.push((root.clone(), listed));
        }
        let of = read
            .iter()
            .find(|(r, _)| *r == root)
            .and_then(|(_, m)| m.as_ref());
        // Past the bound a workspace of no member list lints none of its packages, each named.
        let Some(of) = of else {
            if held <= ONE_BY_ONE_MAX {
                runs.push(p);
            }
            continue;
        };
        match of.iter().find(|m| same(&m.manifest, &p.manifest)) {
            Some(member) => {
                let all = of.iter().map(|m| m.manifest.clone()).collect();
                join(&mut runs, (root, project), member, all);
            }
            None => runs.push(p),
        }
    }
    runs
}

/// How many of the packages whose workspaces are `roots` the workspace `root` holds.
fn held_by(roots: &[Option<String>], root: &str) -> usize {
    roots.iter().filter(|r| r.as_deref() == Some(root)).count()
}

/// The member list `got` of the workspace at `root`, which holds `held` of the run's packages; when
/// cargo gave none, `None` and a note of why and what follows: each package linted by its own
/// manifest, or past [`ONE_BY_ONE_MAX`] none of them.
fn unlisted(
    acc: &mut Acc,
    root: &str,
    got: Result<Vec<Member>, &'static str>,
    held: usize,
) -> Option<Vec<Member>> {
    let why = match got {
        Ok(m) => return Some(m),
        Err(why) => why,
    };
    let then = if held <= ONE_BY_ONE_MAX {
        "so each of them is linted by its own manifest".to_owned()
    } else {
        format!(
            "and its {held} packages are past the {ONE_BY_ONE_MAX} the gate lints one by one, so none of them was linted"
        )
    };
    acc.notes.push(format!(
        "`cargo metadata --manifest-path {root}` {why}: which packages its workspace holds is unknown, {then}"
    ));
    None
}

/// Puts `member` of the workspace at `root` in its run, opening it: over the whole workspace, all
/// of whose members (`all`) it lints, when `project` and the root is the top level's; else naming
/// each member it takes.
fn join(
    runs: &mut Vec<Package>,
    (root, project): (String, bool),
    member: &Member,
    all: Vec<String>,
) {
    let whole = project && root == "Cargo.toml";
    let run = runs
        .iter_mut()
        .find(|r| r.manifest == root && (r.workspace || !r.names.is_empty()));
    match run {
        Some(r) if !whole => {
            r.names.push(member.name.clone());
            r.selects.push(member.manifest.clone());
        }
        Some(_) => {}
        None => runs.push(Package {
            manifest: root,
            names: if whole {
                Vec::new()
            } else {
                vec![member.name.clone()]
            },
            workspace: whole,
            selects: if whole {
                all
            } else {
                vec![member.manifest.clone()]
            },
        }),
    }
}

/// Names each package holding one of `cx`'s files that no clippy run selecting it finished clean
/// as not linted, which leaves the track unknown (realm @nick/craft, node #743). A workspace's
/// virtual root has nothing of its own to lint.
pub(super) fn unlinted(cx: &Cx<'_>, acc: &mut Acc) {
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
pub(super) fn named(left: &[String]) -> String {
    let shown: Vec<&str> = left.iter().take(NAMED_MAX).map(String::as_str).collect();
    let more = left.len().saturating_sub(NAMED_MAX);
    if more == 0 {
        shown.join(", ")
    } else {
        format!("{} and {more} more", shown.join(", "))
    }
}
