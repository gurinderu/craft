//! A workspace as the gate reads it: its root manifest, and what cargo says of its members (`cargo
//! metadata --no-deps`), read as the gate reads paths — separators made one, git's `/` and a Windows
//! cargo's `\` alike — and the JSON found past whatever a dev shell's `shellHook` printed.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::check::Cx;
use super::super::devshell::Shell;
use super::super::lock::Lockfiles;
use super::super::runner::Ran;

/// The manifest of the workspace above `manifest`, itself included: the nearest `Cargo.toml` below
/// the top that declares `[workspace]`; `None` for none.
pub(in crate::gate) fn root_of(top: &Path, manifest: &str) -> Option<String> {
    let root = top
        .join(manifest)
        .ancestors()
        .skip(1)
        .take_while(|d| d.starts_with(top))
        .map(|d| d.join("Cargo.toml"))
        .find(|m| table(m).is_some_and(|t| t.contains_key("workspace")))?;
    Some(root.strip_prefix(top).ok()?.display().to_string())
}

/// The root of the workspace the package at the absolute `manifest` is in, found as cargo finds it:
/// the nearest directory at or above the package's, past the checkout's top too, whose manifest
/// declares `[workspace]` and does not exclude the package; the package's own where none does.
/// `None` where that walk meets a manifest that is not TOML, or a package naming its workspace
/// itself (`package.workspace`).
pub(in crate::gate) fn workspace_dir(manifest: &Path) -> Option<PathBuf> {
    let own = manifest.parent()?;
    for dir in own.ancestors() {
        let at = dir.join("Cargo.toml");
        if !at.is_file() {
            continue;
        }
        let t = table(&at)?;
        if let Some(ws) = t.get("workspace") {
            let lists = |key: &str| {
                let of = ws.get(key).and_then(toml::Value::as_array);
                of.into_iter()
                    .flatten()
                    .filter_map(toml::Value::as_str)
                    .any(|p| manifest.starts_with(dir.join(p)))
            };
            if lists("members") || !lists("exclude") {
                return Some(dir.to_owned());
            }
        } else if t
            .get("package")
            .is_some_and(|p| p.get("workspace").is_some())
        {
            return None;
        }
    }
    Some(own.to_owned())
}

/// Whether `manifest` is a workspace's virtual root: a `[workspace]` with no `[package]`.
pub(in crate::gate) fn virtual_root(top: &Path, manifest: &str) -> bool {
    table(&top.join(manifest))
        .is_some_and(|t| t.contains_key("workspace") && !t.contains_key("package"))
}

/// The TOML table of the manifest at `path`; `None` when it cannot be read as one.
fn table(path: &Path) -> Option<toml::Table> {
    toml::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// A member of a workspace as cargo lists it: its manifest, repository-relative, and its name.
pub(in crate::gate) struct Member {
    pub(in crate::gate) manifest: String,
    pub(in crate::gate) name: String,
}

/// A manifest path with `/` for every separator: git names a path with `/`, a Windows cargo with
/// `\`, and a path built here from both may hold either, so paths are compared in this form.
pub(in crate::gate) fn slashed(path: &str) -> String {
    path.replace('\\', "/")
}

/// Whether the manifest paths `a` and `b` name the same file, whatever separators each holds.
pub(in crate::gate) fn same(a: &str, b: &str) -> bool {
    slashed(a) == slashed(b)
}

/// `path`, absolute as cargo prints it, relative to the top, `/`-separated; `None` outside it. The
/// top is git's, symlinks resolved, and cargo runs in it, so both name a file by the same path.
pub(in crate::gate) fn relative(top: &Path, path: &str) -> Option<String> {
    let top = slashed(&top.display().to_string());
    let path = slashed(path);
    let r = path
        .strip_prefix(top.trim_end_matches('/'))?
        .strip_prefix('/')?;
    Some(r.to_owned())
}

/// Why `cargo metadata` gave no member list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::gate) struct NoList {
    pub(in crate::gate) why: &'static str,
    /// `cargo` is missing or unstartable (not timed out, budget-exhausted, or cancelled), so no
    /// local build can run and CI may stand for it when packages are dropped before `gate_check`.
    pub(in crate::gate) unbuilt: bool,
}

/// The members of the workspace whose root manifest is `root`, as `cargo metadata --no-deps` lists
/// them, run where clippy runs and held to the lockfile as clippy is; why there is no list, when
/// cargo gave none to read.
pub(in crate::gate) fn members(
    cx: &Cx<'_>,
    root: &str,
    shell: Shell,
) -> Result<Vec<Member>, NoList> {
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
    let unbuilt = ran.unstartable(cx.runner.is_cancelled());
    let why = match ran {
        Ran::Exited { ok: true, out, .. } => {
            if let Some(m) = listed(cx.top, &out) {
                return Ok(m);
            }
            "printed no member list"
        }
        Ran::Exited { .. } => "failed",
        Ran::Missing => "cargo is not installed",
        Ran::TimedOut(_) => "hit the gate's time budget",
        Ran::NotStarted(_) => "did not start: the gate's time budget was spent",
        Ran::Broken(_) => "could not run",
    };
    Err(NoList { why, unbuilt })
}

/// The JSON object `cargo metadata` printed in `out`, a flake dev shell's `shellHook` maybe
/// printing to stdout before it: its last line that is one, else what follows the first `{`, else
/// what follows a line that opens one (pretty-printed, after a banner holding a `{` of its own).
pub(in crate::gate) fn object(out: &str) -> Option<Value> {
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
