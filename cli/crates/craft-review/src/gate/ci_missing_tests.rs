//! CI lookup when cargo or cargo-clippy is missing or unstartable (realm @nick/craft, node #487):
//! a green mapped CI check informs the report while the track stays unknown (capping Approve at
//! Warning), a red check blocks even when the local tool is missing or broken, a passed clippy
//! beside a missing seed tool (semgrep) never consults CI (node #743), and timed-out, not-started,
//! or cancelled runs never consult CI.

use std::time::Duration;

use super::ci_world::{
    FMT_GREEN, GH, MAPPED, WF, World, calls, entry, gated, runs, save, short, world,
};
use super::tests::{HANGS, git, tool};
use super::whole_rust_tests::{files as workspace_files, workspace};
use super::{Gate, GateSetup, Status, Track as GateTrack, run, run_whole, unknown};
use crate::cancel::Cancel;
use crate::state::Track;

#[test]
fn missing_cargo_reports_green_ci_and_stays_unknown() {
    let w = world(
        &runs(&[
            ("clippy", "completed", "success"),
            ("tests", "completed", "success"),
        ]),
        FMT_GREEN,
    );
    std::fs::remove_file(w.tools.path().join("cargo")).unwrap();
    let (gate, t) = gated(&w);
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert_eq!(t.missing, ["cargo"], "{t:?}");
    assert!(gate.exit().is_none(), "green CI must not block: {t:?}");
    let via = format!(
        "CI for {}: clippy, test, fmt green (checks clippy, tests, fmt) — informs only, not a pass",
        short(&w)
    );
    assert!(t.provenance.contains(&via), "{}", t.provenance);
    let reason = unknown::reason(&gate).expect("unknown track caps Approve at Warning");
    assert!(
        reason.contains(&via) && !reason.contains("no CI check informed it"),
        "{reason}"
    );
    assert!(!calls(&w, "gh").is_empty(), "CI must be consulted");
}

#[test]
fn missing_cargo_blocks_on_red_ci() {
    let w = world(
        &runs(&[
            ("clippy", "completed", "success"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    std::fs::remove_file(w.tools.path().join("cargo")).unwrap();
    let (gate, t) = gated(&w);
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert_eq!(t.missing, ["cargo"], "{t:?}");
    assert!(
        t.failed_checks
            .iter()
            .any(|f| f.contains("CI tests (test) is red")),
        "{t:?}"
    );
    assert_eq!(gate.exit().unwrap().verdict, "Block");
}

#[test]
fn missing_cargo_clippy_consults_ci_for_green_and_red() {
    let green = world(
        &runs(&[
            ("clippy", "completed", "success"),
            ("tests", "completed", "success"),
        ]),
        FMT_GREEN,
    );
    tool(
        green.tools.path(),
        "cargo",
        "echo 'error: no such command: `clippy`' >&2; exit 101",
    );
    let (gate, t) = gated(&green);
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert_eq!(t.missing, ["clippy"], "{t:?}");
    assert!(gate.exit().is_none(), "{t:?}");
    let via = format!(
        "CI for {}: clippy, test, fmt green (checks clippy, tests, fmt) — informs only, not a pass",
        short(&green)
    );
    assert!(t.provenance.contains(&via), "{}", t.provenance);
    let reason = unknown::reason(&gate).expect("unknown track caps Approve at Warning");
    assert!(
        reason.contains(&via) && !reason.contains("no CI check informed it"),
        "{reason}"
    );

    let red = world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "success"),
        ]),
        FMT_GREEN,
    );
    tool(
        red.tools.path(),
        "cargo",
        "echo 'error: the binary `cargo-clippy` is not installed' >&2; exit 101",
    );
    let (gate, t) = gated(&red);
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert_eq!(t.missing, ["clippy"], "{t:?}");
    assert!(
        t.failed_checks
            .iter()
            .any(|f| f.contains("CI clippy (clippy) is red")),
        "{t:?}"
    );
    assert_eq!(gate.exit().unwrap().verdict, "Block");
}

#[test]
fn passed_clippy_with_missing_semgrep_does_not_consult_ci() {
    let w = world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    tool(w.tools.path(), "cargo", "exit 0");
    std::fs::create_dir(w.repo.path().join(".semgrep")).unwrap();
    let (gate, t) = gated(&w);
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert_eq!(t.missing, ["semgrep"], "{t:?}");
    assert_eq!(t.unanswered, ["semgrep is not installed"], "{t:?}");
    assert!(
        calls(&w, "gh").is_empty(),
        "CI does not stand for seed tools (#743)"
    );
    let reason = unknown::reason(&gate).expect("missing semgrep caps Approve at Warning");
    assert!(
        reason.contains("semgrep is not installed") && reason.contains("no CI check informed it"),
        "{reason}"
    );
}

fn gated_with(w: &World, budget: Duration, cancel: Cancel) -> (Gate, GateTrack) {
    let setup = GateSetup {
        budget,
        path: Some(w.tools.path().as_os_str().to_owned()),
        scope: None,
        projects: Some(w.projects.path().to_owned()),
        locked: false,
        cancel,
    };
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, _) = run(
        w.repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", vec!["src/lib.rs".into()])],
        &setup,
        run_dir.path(),
    );
    let t = gate.tracks[0].clone();
    (gate, t)
}

fn large_world(runs: &str, statuses: &str) -> World {
    let repo = workspace(&[]);
    let top = repo.path();
    std::fs::create_dir_all(top.join(".github/workflows")).unwrap();
    std::fs::write(top.join(WF), MAPPED).unwrap();
    git(top, &["add", WF]);
    git(top, &["commit", "-qm", "ci"]);
    let (tools, projects) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "gh", GH);
    std::fs::write(tools.path().join("runs.json"), runs).unwrap();
    std::fs::write(tools.path().join("status.json"), statuses).unwrap();
    let ci = vec![
        entry(
            top,
            "clippy",
            "clippy",
            "cargo clippy --all-targets -- -D warnings",
        ),
        entry(top, "tests", "test", "cargo test --locked"),
        entry(top, "fmt", "fmt", "cargo fmt --check"),
    ];
    save(projects.path(), top, ci);
    World {
        repo,
        tools,
        projects,
    }
}

fn gated_whole(w: &World, budget: Duration, cancel: Cancel) -> (Gate, GateTrack) {
    let setup = GateSetup {
        budget,
        path: Some(w.tools.path().as_os_str().to_owned()),
        scope: None,
        projects: Some(w.projects.path().to_owned()),
        locked: false,
        cancel,
    };
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, _) = run_whole(
        w.repo.path(),
        (&[Track::new("rust", workspace_files())], true),
        &setup,
        run_dir.path(),
    );
    let t = gate.tracks[0].clone();
    (gate, t)
}

fn assert_ci_not_consulted(w: &World, t: &GateTrack) {
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(calls(w, "gh").is_empty(), "CI must not be called: {t:?}");
    assert!(
        !t.notes.iter().any(|n| n.contains("CI was not read")),
        "from_ci must not run: {t:?}"
    );
    assert!(
        !t.provenance.contains("CI for "),
        "CI must not inform provenance: {t:?}"
    );
}

#[cfg(unix)]
#[test]
fn timed_out_cargo_does_not_consult_ci() {
    let w = world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    tool(w.tools.path(), "cargo", HANGS);
    let (_, t) = gated_with(&w, Duration::from_secs(1), Cancel::default());
    assert!(t.provenance.contains(": timed out"), "{t:?}");
    assert_ci_not_consulted(&w, &t);
}

#[test]
fn not_started_cargo_does_not_consult_ci() {
    let w = world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    let (_, t) = gated_with(&w, Duration::ZERO, Cancel::default());
    assert!(t.provenance.contains(": not started"), "{t:?}");
    assert_ci_not_consulted(&w, &t);
}

#[test]
fn cancelled_cargo_does_not_consult_ci() {
    let w = world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    let cancel = Cancel::default();
    cancel.cancel();
    let (_, t) = gated_with(&w, Duration::from_secs(30), cancel);
    assert!(t.provenance.contains(": could not run"), "{t:?}");
    assert!(
        t.notes.iter().any(|n| n.contains(crate::cancel::STOPPED)),
        "{t:?}"
    );
    assert_ci_not_consulted(&w, &t);
}

#[cfg(unix)]
#[test]
fn unstartable_cargo_consults_ci_for_green_and_red() {
    let green = world(
        &runs(&[
            ("clippy", "completed", "success"),
            ("tests", "completed", "success"),
        ]),
        FMT_GREEN,
    );
    std::fs::remove_file(green.tools.path().join("cargo")).unwrap();
    std::fs::write(green.tools.path().join("cargo"), "not a program").unwrap();
    let (gate, t) = gated(&green);
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(t.missing.is_empty(), "broken, not missing: {t:?}");
    assert!(t.provenance.contains(": could not run"), "{t:?}");
    let via = format!(
        "CI for {}: clippy, test, fmt green (checks clippy, tests, fmt) — informs only, not a pass",
        short(&green)
    );
    assert!(t.provenance.contains(&via), "{}", t.provenance);
    assert!(gate.exit().is_none(), "{t:?}");
    assert!(!calls(&green, "gh").is_empty(), "CI must be consulted");

    let red = world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "success"),
        ]),
        FMT_GREEN,
    );
    std::fs::remove_file(red.tools.path().join("cargo")).unwrap();
    std::fs::write(red.tools.path().join("cargo"), "not a program").unwrap();
    let (gate, t) = gated(&red);
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert!(t.missing.is_empty(), "broken, not missing: {t:?}");
    assert!(
        t.failed_checks
            .iter()
            .any(|f| f.contains("CI clippy (clippy) is red")),
        "{t:?}"
    );
    assert_eq!(gate.exit().unwrap().verdict, "Block");
}

#[test]
fn missing_cargo_on_large_workspace_audit_consults_ci_for_green_and_red() {
    let green = large_world(
        &runs(&[
            ("clippy", "completed", "success"),
            ("tests", "completed", "success"),
        ]),
        FMT_GREEN,
    );
    let (gate, t) = gated_whole(&green, Duration::from_secs(30), Cancel::default());
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(gate.exit().is_none(), "green CI must not block: {t:?}");
    let via = format!(
        "CI for {}: clippy, test, fmt green (checks clippy, tests, fmt) — informs only, not a pass",
        short(&green)
    );
    assert!(t.provenance.contains(&via), "{}", t.provenance);
    assert!(!calls(&green, "gh").is_empty(), "CI must be consulted");

    let red = large_world(
        &runs(&[
            ("clippy", "completed", "success"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    let (gate, t) = gated_whole(&red, Duration::from_secs(30), Cancel::default());
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert!(
        t.failed_checks
            .iter()
            .any(|f| f.contains("CI tests (test) is red")),
        "{t:?}"
    );
    assert_eq!(gate.exit().unwrap().verdict, "Block");
}

#[cfg(unix)]
#[test]
fn unstartable_cargo_on_large_workspace_audit_consults_ci() {
    let red = large_world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "success"),
        ]),
        FMT_GREEN,
    );
    std::fs::write(red.tools.path().join("cargo"), "not a program").unwrap();
    let (gate, t) = gated_whole(&red, Duration::from_secs(30), Cancel::default());
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert!(
        t.failed_checks
            .iter()
            .any(|f| f.contains("CI clippy (clippy) is red")),
        "{t:?}"
    );
    assert_eq!(gate.exit().unwrap().verdict, "Block");
}

#[test]
fn cancelled_or_failed_metadata_on_large_workspace_audit_does_not_consult_ci() {
    let cancelled = large_world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    let cancel = Cancel::default();
    cancel.cancel();
    let (_, t) = gated_whole(&cancelled, Duration::from_secs(30), cancel);
    assert_ci_not_consulted(&cancelled, &t);

    let failed = large_world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    tool(failed.tools.path(), "cargo", "exit 101");
    let (_, t) = gated_whole(&failed, Duration::from_secs(30), Cancel::default());
    assert_ci_not_consulted(&failed, &t);
}
