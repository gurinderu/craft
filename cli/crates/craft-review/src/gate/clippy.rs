//! clippy as the Rust gate runs it: one run per changed package with the project's own lint
//! levels — a compile error or a lint the project denies is red, a warning on a line the change
//! added a `clippy` seed — and the pedantic and nursery pass, whose warnings there are
//! `clippy-pedantic` seeds; each diagnostic placed from the package it was reported in, and one that
//! could be at two files at neither, so no scan vouches for them. A run may report on another
//! package's file, so a due one that did not finish clean leaves its pass's name on the track
//! ([`super::Track::unfinished`]), and none of that pass's scans retires a finding.

use std::path::{Path, PathBuf};

use craft_store::git::lexical;
use serde_json::Value;

use super::cause::cargo_why;
use super::check::{Acc, Cx, Over, Seed};
use super::devshell::Shell;
use super::lock::Lockfiles;
use super::whole_rust::meta::{relative, same, slashed, workspace_dir};
use super::{Status, ToolDiag, ToolScan};

/// What one clippy run lints: a manifest, repository-relative, and the packages of its workspace
/// it names (`-p`, each), or its whole workspace (`--workspace`); naming none, the manifest's own
/// package. `selects` is the manifest of each package it lints, what a run that finished clean
/// counts as linted.
pub(super) struct Package {
    pub manifest: String,
    pub names: Vec<String>,
    pub workspace: bool,
    pub selects: Vec<String>,
}

impl Package {
    /// The manifest's own package, or the one package `name` of its workspace.
    pub(super) fn one(manifest: String, name: Option<String>) -> Self {
        Self {
            selects: vec![manifest.clone()],
            manifest,
            names: name.into_iter().collect(),
            workspace: false,
        }
    }

    /// How clippy is pointed at it: `--manifest-path`, and `-p` with each name or `--workspace`.
    fn args(&self) -> Vec<&str> {
        let mut args = vec!["--manifest-path", self.manifest.as_str()];
        for n in &self.names {
            args.extend(["-p", n.as_str()]);
        }
        if self.workspace {
            args.push("--workspace");
        }
        args
    }
}

/// Why a lockfile cargo would update leaves the build unknown in craft's own worktree of a PR.
const LOCKED: &str = "the review ran in craft's own worktree of the PR, shared by every run on its head, so clippy ran `--locked` and wrote no tracked file there: the PR's Cargo.lock is not up to date with its manifests";

/// Why it leaves an audit's build unknown: the audit writes no tracked file of the checkout it reads.
const AUDIT_LOCKED: &str = "the audit reads the checkout as it stands and writes none of its tracked files, so clippy ran `--locked`: its Cargo.lock is not up to date with its manifests — the build signal is unknown, not a failure";

/// The error of a crate built by another rustc than the one reading it: a clippy-driver of another
/// toolchain than the build's, never the change's.
const MISMATCH: &str = "E0514";

/// At most this many red diagnostics are listed per package.
const ERRORS_MAX: usize = 5;

/// One diagnostic of clippy's JSON output: its level, lint, message and primary place.
struct Diag {
    level: String,
    code: String,
    message: String,
    file: String,
    line: u32,
    /// The manifest of the package it was reported in.
    manifest: String,
}

/// The compiler messages of `out`, each with a primary span.
fn diags(out: &str) -> Vec<Diag> {
    out.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v.get("reason").and_then(Value::as_str) == Some("compiler-message"))
        .filter_map(|v| {
            let m = v.get("message")?;
            let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            let span = m
                .get("spans")?
                .as_array()?
                .iter()
                .find(|s| s.get("is_primary") == Some(&Value::Bool(true)))?;
            Some(Diag {
                level: s(m, "level"),
                code: m.get("code").map_or_default(|c| s(c, "code")),
                message: s(m, "message"),
                file: s(span, "file_name"),
                manifest: s(&v, "manifest_path"),
                line: span
                    .get("line_start")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(0),
            })
        })
        .collect()
}

/// Where a diagnostic is.
enum Place<'a> {
    /// At this changed file.
    Changed(&'a str),
    /// At a file the change did not touch.
    Elsewhere,
    /// Nobody can say: at any of these changed files.
    Unsure(Vec<&'a str>),
}

/// The place of a diagnostic that may be at any of the changed files.
fn anywhere<'a>(cx: &'a Cx<'_>) -> Place<'a> {
    Place::Unsure(cx.files.iter().map(String::as_str).collect())
}

/// Where `d`, printed by the run on `package`, is. cargo runs rustc in the root of the run's
/// workspace, so `d.file` is named from there, or absolutely for a package outside it: the file is
/// looked for, by its exact path with `.` and `..` resolved (rustc leaves them in the place of a
/// `#[path]` module), in the directory of the package `d` was reported in and each above it, past
/// the checkout's top too. A name several of them hold is the one in the workspace's root, known
/// when the run's package and `d`'s have the same ([`workspace_dir`]), and otherwise
/// [`Place::Unsure`], as is a relative name none holds. With no package named, [`Cx::changed`] by
/// the path's tail.
fn place<'a>(cx: &'a Cx<'_>, package: &Package, d: &Diag) -> Place<'a> {
    if d.manifest.is_empty() {
        return cx.changed(&d.file).map_or(Place::Elsewhere, Place::Changed);
    }
    let manifest = cx.top.join(slashed(&d.manifest));
    let file = slashed(&d.file);
    let mut held: Vec<PathBuf> = manifest
        .ancestors()
        .skip(1)
        .map(|a| lexical(&a.join(&file)))
        .filter(|p| p.is_file())
        .collect();
    held.dedup();
    if let [_, _, ..] = held.as_slice()
        && let Some(root) = workspace_dir(&manifest)
        && workspace_dir(&cx.top.join(slashed(&package.manifest))).as_ref() == Some(&root)
        && let at = lexical(&root.join(&file))
        && held.contains(&at)
    {
        held = vec![at];
    }
    let changed = |p: &PathBuf| cx.exact_changed(&p.to_string_lossy());
    match held.as_slice() {
        [] if Path::new(&file).is_absolute() => Place::Elsewhere,
        [] => anywhere(cx),
        [one] => changed(one).map_or(Place::Elsewhere, Place::Changed),
        several => Place::Unsure(several.iter().filter_map(changed).collect()),
    }
}

/// What the gate's own clippy run is named as a tool, in its seeds and its scans.
pub(super) const PLAIN_PASS: &str = "clippy";

/// What the pedantic and nursery pass is named as a tool.
pub(super) const PEDANTIC_PASS: &str = "clippy-pedantic";

/// The extra lint levels of the pedantic pass.
const PEDANTIC: [&str; 5] = ["--", "-W", "clippy::pedantic", "-W", "clippy::nursery"];

/// How a clippy run on `package` is named: what a verifier re-runs it by.
fn label(package: &Package, pedantic: bool, locked: bool, shell: Shell) -> String {
    format!(
        "`{}cargo clippy {} --all-targets{}{}`",
        shell.prefix(),
        package.args().join(" "),
        if locked { " --locked" } else { "" },
        if pedantic {
            " -- -W clippy::pedantic -W clippy::nursery"
        } else {
            ""
        }
    )
}

/// Why [`clippy`] gave no run to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoClippy {
    /// Cargo or cargo-clippy is missing, or could not run without cancellation: CI may stand for
    /// it.
    Unbuilt,
    /// Timed out, budget-exhausted, or stopped by cancellation: do not consult CI.
    Stopped,
}

/// One clippy run on `manifest`, in `shell`, the pedantic pass when `pedantic`, each warning on a
/// line the change added a seed: whether it exited clean, its diagnostics, its stderr and its
/// label; [`NoClippy`] when it gave none to read.
fn clippy(
    cx: &Cx<'_>,
    acc: &mut Acc,
    (package, shell): (&Package, Shell),
    pedantic: bool,
) -> Result<(bool, Vec<Diag>, String, String), NoClippy> {
    let kept = Lockfiles::keep(cx.top, &package.manifest);
    let locked = cx.locked && kept.held();
    let label = label(package, pedantic, locked, shell);
    let mut args = vec!["clippy"];
    args.extend(package.args());
    args.extend(["--all-targets", "--message-format=json"]);
    if locked {
        args.push("--locked");
    }
    if pedantic {
        args.extend(PEDANTIC);
    }
    let (program, args) = shell.command(&args);
    let ran = cx.runner.run(cx.top, program, &args);
    drop(kept);
    let unbuilt = ran.unstartable(cx.runner.is_cancelled());
    let Some((ok, out, err)) = acc.exited(&label, program, ran) else {
        return Err(if unbuilt {
            NoClippy::Unbuilt
        } else {
            NoClippy::Stopped
        });
    };
    if !ok
        && (err.contains("no such command: `clippy`")
            || err.contains("cargo-clippy` is not installed"))
    {
        acc.missing(&label, "clippy");
        return Err(NoClippy::Unbuilt);
    }
    let all = diags(&out);
    let tool = if pedantic { PEDANTIC_PASS } else { PLAIN_PASS };
    for d in all.iter().filter(|d| d.level == "warning") {
        if let Place::Changed(file) = place(cx, package, d)
            && cx.lines.touches(file, d.line)
        {
            acc.seed(
                cx,
                &Seed {
                    tool,
                    rule: &d.code,
                    severity: "Low",
                    title: &d.message,
                    file,
                    line: d.line,
                    rule_id: "",
                },
            );
        }
    }
    Ok((ok, all, err, label))
}

/// The changed `.rs` files in `cx.files` held by `package`: those whose nearest `Cargo.toml`
/// matches one of `package.selects`.
fn package_files(cx: &Cx<'_>, package: &Package) -> Vec<String> {
    cx.files
        .iter()
        .filter(|f| f.ends_with(".rs"))
        .filter(|f| {
            super::rust::file_manifest(cx.top, f)
                .is_some_and(|m| package.selects.iter().any(|s| same(s, &m)))
        })
        .cloned()
        .collect()
}

/// Records what a clippy run that finished clean scanned: `package`'s changed `.rs` files, and
/// every raw warning on a changed file before `cx.lines.touches` line filtering, one of another
/// package's too. A file a warning may be at but could not be placed in is not vouched for: it is
/// left out of the scan's files, and carries an unnamed diagnostic, which no other run's clean scan
/// of it outweighs.
fn record_scan(cx: &Cx<'_>, acc: &mut Acc, package: &Package, tool: &str, all: &[Diag]) {
    let mut files = package_files(cx, package);
    let mut findings = Vec::new();
    let mut keep = |file: &str, code: &str, message: &str| {
        let diag = ToolDiag {
            file: file.to_owned(),
            rule: crate::tool::rule_key_of(code),
            title: crate::tool::title_key_of(message),
        };
        if !findings.contains(&diag) {
            findings.push(diag);
        }
    };
    for d in all.iter().filter(|d| d.level == "warning") {
        // With no package named, a file its path is the tail of may not be the one meant.
        let at = if d.manifest.is_empty() {
            anywhere(cx)
        } else {
            place(cx, package, d)
        };
        match at {
            Place::Elsewhere => {}
            Place::Changed(file) => keep(file, &d.code, &d.message),
            Place::Unsure(may) => {
                files.retain(|f| !may.contains(&f.as_str()));
                for f in may {
                    keep(f, "", "");
                }
            }
        }
    }
    if files.is_empty() && findings.is_empty() {
        return;
    }
    acc.tool_scans.push(ToolScan {
        tool: tool.to_owned(),
        files,
        findings,
    });
}

/// The pedantic and nursery pass on `package` in `shell`, its warnings seeds: whether it ran.
/// Records a `ToolScan` when it exited cleanly, and otherwise, run or not, leaves the pass
/// unfinished.
pub(super) fn pedantic(cx: &Cx<'_>, acc: &mut Acc, package: &Package, shell: Shell) -> bool {
    let ran = clippy(cx, acc, (package, shell), true);
    if let Ok((true, all, _, _)) = &ran {
        record_scan(cx, acc, package, PEDANTIC_PASS, all);
    } else {
        acc.left_unfinished(PEDANTIC_PASS);
    }
    ran.is_ok()
}

/// The gate's clippy run on `package` in `shell`: red on a compile error or a lint the project
/// denies, its warnings seeds. Records a `ToolScan` only when it passes; any other outcome is for
/// the caller to leave unfinished.
pub(super) fn gate_check(cx: &Cx<'_>, acc: &mut Acc, package: &Package, shell: Shell) -> Status {
    let manifest = &package.manifest;
    let (ok, all, err, label) = match clippy(cx, acc, (package, shell), false) {
        Ok(ran) => ran,
        Err(why) => {
            if why == NoClippy::Unbuilt {
                // No build could run (cargo or cargo-clippy missing, or unstartable without
                // cancellation): CI may inform the track or block on a red check (realm
                // @nick/craft, node #487). Timed-out, not-started, and cancelled runs do not
                // consult CI.
                acc.unbuilt = true;
            }
            return Status::Unknown;
        }
    };
    let red: Vec<&Diag> = all.iter().filter(|d| d.level == "error").collect();
    if red.iter().any(|d| d.code == MISMATCH) {
        acc.unbuilt = true;
        acc.parts
            .push(format!("{label}: toolchain mismatch: {MISMATCH}"));
        acc.notes.push(format!(
            "{label} failed with {MISMATCH}, a crate built by another rustc: clippy's driver is not the build's rustc — this machine's toolchain, not the change — so the build signal is unknown, not a failure"
        ));
        return Status::Unknown;
    }
    if !red.is_empty() {
        acc.parts.push(format!("{label}: red"));
        for d in red.iter().take(ERRORS_MAX) {
            // A run over several packages names each error by the package cargo reported it in.
            let of = relative(cx.top, &d.manifest).unwrap_or_else(|| manifest.clone());
            acc.failed.push(format!(
                "clippy ({of}): {} at {}:{}",
                d.message, d.file, d.line
            ));
        }
        let more = red.len().saturating_sub(ERRORS_MAX);
        if more > 0 {
            acc.failed
                .push(format!("clippy ({manifest}): and {more} more error(s)"));
        }
        return Status::Fail;
    }
    if !ok {
        acc.unbuilt = true;
        acc.parts.push(format!("{label}: did not finish"));
        acc.notes.push(format!(
            "{label} exited non-zero with no compiler error — the build signal is unknown: {}",
            cargo_why(&err)
        ));
        if err.contains("--locked was passed") {
            let why = if cx.over == Over::Change {
                LOCKED
            } else {
                AUDIT_LOCKED
            };
            acc.notes.push(why.into());
        }
        return Status::Unknown;
    }
    record_scan(cx, acc, package, PLAIN_PASS, &all);
    acc.parts.push(format!("{label}: pass"));
    Status::Pass
}
