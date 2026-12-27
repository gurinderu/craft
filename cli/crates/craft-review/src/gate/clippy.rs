//! clippy as the Rust gate runs it: one run per changed package with the project's own lint
//! levels — a compile error or a lint the project denies is red, a warning on a line the change
//! added a `clippy` seed — and the pedantic and nursery pass, whose warnings there are
//! `clippy-pedantic` seeds; each warning placed on the real file its name, from the root of the
//! workspace, leads to, one whose file cannot be told noted.

use std::cell::LazyCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use craft_store::git::lexical;
use serde_json::Value;

use super::Status;
use super::cause::cargo_why;
use super::check::{Acc, Cx, Over, Seed};
use super::devshell::Shell;
use super::lock::Lockfiles;
use super::whole_rust::meta::{located, relative, slashed};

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
#[derive(Clone, PartialEq, Eq)]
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

/// Which file a diagnostic names cannot be told.
struct Untold;

/// The file `named` leads to on disk, symlinks followed before a `..` after them is taken; as
/// written, its `..` collapsed, where it cannot be resolved.
fn real(named: &Path) -> PathBuf {
    named.canonicalize().unwrap_or_else(|_| lexical(named))
}

/// The changed file the absolute `named` leads to, `None` for another file. rustc names a file
/// through a symlink as the crate does, git by where it really is, so the name as written, its
/// `..` collapsed, is taken only where it is that same file and no symlink itself: git's lines of
/// a symlink are where it leads. Else the real file is looked for, from the checkout's real top. A
/// name that cannot be resolved is taken as written.
pub(super) fn led_to<'a>(cx: &'a Cx<'_>, named: &Path) -> Option<&'a str> {
    let written = lexical(named);
    let Ok(file) = named.canonicalize() else {
        return cx.exact(&written);
    };
    let same = !written.is_symlink() && real(&written) == file;
    cx.exact(&written).filter(|_| same).or_else(|| {
        // Both canonical, so a prefix Windows puts on such a path is on both.
        let below = file.strip_prefix(real(cx.top)).ok()?;
        cx.exact(&cx.top.join(below))
    })
}

/// The changed file a diagnostic is at, `None` for another file. rustc names it from the root of
/// the workspace the run lints, the package's directory or one above it, past the checkout's top
/// too, a `#[path]` module's `..` and a symlink on the way left in, so a file is looked for by the
/// name as it stands: with its `..` collapsed it may be another's. The one real file the name leads
/// to there decides, however many directories lead to it; where it leads to several, as
/// `Cargo.toml` does under a member with a manifest of its own, the one it leads to from `root`,
/// asked for only then, and none is guessed without it. An absolute name decides itself. Without a
/// package named, the path as a changed file's own or its tail.
fn place<'a, 'r>(
    cx: &'a Cx<'_>,
    d: &Diag,
    root: impl FnOnce() -> Option<&'r Path>,
) -> Result<Option<&'a str>, Untold> {
    if d.manifest.is_empty() {
        return Ok(cx.changed(&d.file));
    }
    let file = slashed(&d.file);
    if Path::new(&file).has_root() {
        return Ok(led_to(cx, Path::new(&file)));
    }
    let manifest = cx.top.join(slashed(&d.manifest));
    // Each real file the name leads to, with the nearest name that does.
    let mut held: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    for dir in manifest.ancestors().skip(1) {
        let named = dir.join(&file);
        if named.is_file() {
            held.entry(real(&named)).or_insert(named);
        }
    }
    let named = if held.len() > 1 {
        root()
            .map(|r| r.join(&file))
            .filter(|n| held.contains_key(&real(n)))
    } else {
        held.into_values().next()
    };
    Ok(led_to(cx, &named.ok_or(Untold)?))
}

/// The warnings of a gate's clippy runs that could not be placed, each once: `--all-targets` and
/// the pedantic pass print one again.
#[derive(Default)]
pub(super) struct Unplaced(Vec<Diag>);

impl Unplaced {
    fn add(&mut self, d: &Diag) {
        if !self.0.contains(d) {
            self.0.push(d.clone());
        }
    }

    /// Notes how many there are and the first files they name; nothing when there are none.
    pub(super) fn note(&self, acc: &mut Acc) {
        let mut files: Vec<&str> = Vec::new();
        for d in &self.0 {
            if !files.contains(&d.file.as_str()) {
                files.push(&d.file);
            }
        }
        if files.is_empty() {
            return;
        }
        let more = if files.len() > 2 { ", …" } else { "" };
        files.truncate(2);
        acc.notes.push(format!(
            "clippy: {} warning(s) not checked against the reviewed lines, the file each names not told: no directory from its package's upward holds it, or several do and cargo named no workspace root among them: {}{more}",
            self.0.len(),
            files.join(", ")
        ));
    }
}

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
/// label; [`NoClippy`] when it gave none to read. A warning that cannot be placed goes to
/// `unplaced`.
fn clippy(
    cx: &Cx<'_>,
    (acc, unplaced): (&mut Acc, &mut Unplaced),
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
    let tool = if pedantic {
        "clippy-pedantic"
    } else {
        "clippy"
    };
    let root = LazyCell::new(|| located(cx, &package.manifest, shell));
    for d in all.iter().filter(|d| d.level == "warning") {
        let Ok(at) = place(cx, d, || root.as_deref()) else {
            unplaced.add(d);
            continue;
        };
        if let Some(file) = at.filter(|f| cx.lines.touches(f, d.line)) {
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

/// The pedantic and nursery pass on `package` in `shell`, its warnings seeds: whether it ran.
pub(super) fn pedantic(
    cx: &Cx<'_>,
    (acc, unplaced): (&mut Acc, &mut Unplaced),
    package: &Package,
    shell: Shell,
) -> bool {
    clippy(cx, (acc, unplaced), (package, shell), true).is_ok()
}

/// The gate's clippy run on `package` in `shell`: red on a compile error or a lint the project
/// denies, its warnings seeds.
pub(super) fn gate_check(
    cx: &Cx<'_>,
    (acc, unplaced): (&mut Acc, &mut Unplaced),
    package: &Package,
    shell: Shell,
) -> Status {
    let manifest = &package.manifest;
    let (ok, all, err, label) = match clippy(cx, (acc, unplaced), (package, shell), false) {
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
    acc.parts.push(format!("{label}: pass"));
    Status::Pass
}
