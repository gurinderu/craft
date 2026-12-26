//! The Rust gate (`rustGate` in `integrations/shared/review-profiles.mjs`, its deterministic part): clippy on the
//! changed packages with the project's own lint levels — a compile error or a lint the project
//! denies is red, a warning on a line the change added a `clippy` seed — then a pedantic and
//! nursery pass whose new warnings there are `clippy-pedantic` seeds, and beside them semgrep with
//! the repository's own rules over the changed files, each result a `semgrep` seed — not answered,
//! it leaves the track unknown (realm @nick/craft, node #743). The changed packages of one
//! workspace go to one run (`gate/workspaces.rs`). A run scoped to a package's directory (`path`)
//! lints that package alone, by name: per-crate runs of one workspace then do not lint each other's
//! packages. cargo runs inside the checkout's flake dev shell when it has one (`gate/devshell.rs`).

use std::path::Path;

use super::Status;
use super::check::{Acc, Cx, Over};
use super::ci;
use super::clippy::{PEDANTIC_PASS, PLAIN_PASS, Package, gate_check, pedantic};
use super::devshell::{Shell, shell};
use super::semgrep::semgrep;
use super::whole_rust;
use super::workspaces::{by_workspace, capped, uncovered};

/// The Rust gate over `cx`. semgrep shares no lock with cargo, so it runs beside the clippy runs
/// from the gate's start: its time is its own, never what they left of the budget (realm
/// @nick/craft, node #898).
pub(super) fn gate(cx: &Cx<'_>, acc: &mut Acc) {
    let (cut, beside) = std::thread::scope(|s| {
        let semgrep = s.spawn(|| {
            let mut own = Acc::default();
            semgrep(cx, &mut own);
            own
        });
        let cut = checks(cx, acc);
        (cut, semgrep.join())
    });
    // Read before the seed tools: one that does not answer then makes the track unknown, and the
    // mutants still run on what the checks passed (realm @nick/craft, node #743) — so too past the
    // cap: a package there holding the change's mutants has its unit tests built by its mutants
    // run's own baseline first; one holding none is built by nothing.
    acc.checks_passed = acc.status == Some(Status::Pass);
    if acc.status != Some(Status::Fail) {
        uncovered(acc, &cut);
    }
    folded(acc, beside);
}

/// Folds in what the semgrep thread gathered; a thread that panicked leaves semgrep unanswered.
fn folded(acc: &mut Acc, beside: std::thread::Result<Acc>) {
    match beside {
        Ok(own) => acc.fold(own),
        Err(_) => acc.no_answer("semgrep", "stopped unexpectedly"),
    }
}

/// The clippy runs over `cx`, then the pedantic pass on what built and CI where nothing could; the
/// packages of a change the cap left to no run.
fn checks(cx: &Cx<'_>, acc: &mut Acc) -> Vec<String> {
    let mut manifests = match cx.over {
        Over::Change => packages(cx),
        Over::Whole { .. } => whole_rust::own(cx),
    };
    if manifests.is_empty() {
        acc.parts.push(format!(
            "clippy: no Cargo package holds the {} files",
            cx.files_are()
        ));
        acc.check(Status::Nothing);
    }
    let shell = if manifests.is_empty() {
        Shell::Outside
    } else {
        shell(cx, acc)
    };
    // One run per workspace, as cargo says its members are.
    if !shell.is_broken() {
        manifests = match cx.over {
            Over::Change => by_workspace(cx, acc, manifests, shell),
            Over::Whole { project } => whole_rust::grouped(cx, acc, manifests, (project, shell)),
        };
    }
    // A whole scope lints every package it took: none is left out by a cap. Nor is any where the
    // dev shell does not enter: every package is then unbuilt, said below. Where cargo is missing
    // or the budget lets no run start, each kept run says so beside the cap's lines, which count
    // only the packages the cap left.
    let cut = if cx.over == Over::Change && !shell.is_broken() {
        capped(acc, &mut manifests)
    } else {
        Vec::new()
    };
    acc.dev_shell = shell == Shell::Inside;
    if let Shell::Broken { unbuilt } = shell {
        // No build ran: CI may stand for it when the dev shell itself could not build, never on
        // timeout, spent budget, or cancellation.
        acc.unbuilt = unbuilt;
        acc.left_unfinished(PLAIN_PASS);
        acc.check(Status::Unknown);
    } else {
        for m in &manifests {
            let s = gate_check(cx, acc, m, shell);
            if s == Status::Pass {
                acc.linted.extend(m.selects.iter().cloned());
            } else {
                acc.left_unfinished(PLAIN_PASS);
            }
            acc.check(s);
        }
    }
    // Seeds only, on what built: a pass the budget cuts short is named and skipped.
    if acc.status == Some(Status::Pass) {
        let before = acc.seeds.len();
        let ran: usize = manifests
            .iter()
            .filter(|m| pedantic(cx, acc, m, shell))
            .map(|m| m.selects.len())
            .sum();
        acc.parts.push(format!(
            "the pedantic and nursery pass (`-- -W clippy::pedantic -W clippy::nursery`) on {ran} package(s): {} seed(s)",
            acc.seeds.len() - before
        ));
    } else if !manifests.is_empty() {
        acc.left_unfinished(PEDANTIC_PASS);
    }
    // A package of a whole scope no clippy run linted to its end leaves no pass, and is named.
    if cx.over != Over::Change && acc.status != Some(Status::Fail) {
        whole_rust::unlinted(cx, acc);
    }
    // After the pedantic pass, which a build CI stands for does not run (realm @nick/craft,
    // node #482).
    if acc.unbuilt && acc.status == Some(Status::Unknown) {
        ci::from_ci(cx, acc);
    }
    cut
}

/// The packages clippy lints: the scope's own when the run is scoped to a package's directory or
/// one inside it, else each package holding a changed file.
fn packages(cx: &Cx<'_>) -> Vec<Package> {
    if let Some(p) = cx.scope.and_then(|s| scoped(cx.top, s)) {
        return vec![p];
    }
    manifests(cx)
        .into_iter()
        .map(|manifest| Package::one(manifest, None))
        .collect()
}

/// The package holding `scope`: the nearest `Cargo.toml` at or above it, below the top, when it
/// declares a package; `None` when there is none, or when that manifest is a workspace's root
/// (virtual or a package too): the scope may then hold member crates its `-p` would leave unlinted,
/// so each changed package is linted by its manifest instead.
pub(super) fn scoped(top: &Path, scope: &str) -> Option<Package> {
    let at = top.join(scope);
    let start = if at.is_file() { at.parent()? } else { &at };
    let dir = start
        .ancestors()
        .take_while(|d| d.starts_with(top))
        .find(|d| d.join("Cargo.toml").is_file())?;
    let manifest = dir.join("Cargo.toml");
    let table: toml::Table = toml::from_str(&std::fs::read_to_string(&manifest).ok()?).ok()?;
    if table.contains_key("workspace") {
        return None;
    }
    let name = table.get("package")?.get("name")?.as_str()?.to_owned();
    Some(Package::one(
        manifest.strip_prefix(top).ok()?.display().to_string(),
        Some(name),
    ))
}

/// The nearest `Cargo.toml` holding `file`, relative to `top`.
pub(super) fn file_manifest(top: &Path, file: &str) -> Option<String> {
    Path::new(file).ancestors().skip(1).find_map(|d| {
        let m = d.join("Cargo.toml");
        top.join(&m).is_file().then(|| m.display().to_string())
    })
}

/// The manifest of each package holding a changed file: its nearest `Cargo.toml` below the top.
pub(super) fn manifests(cx: &Cx<'_>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in cx.files {
        if let Some(m) = file_manifest(cx.top, f).filter(|m| !out.contains(m)) {
            out.push(m);
        }
    }
    out
}

#[cfg(test)]
mod beside_tests;
