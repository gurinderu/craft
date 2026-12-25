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

    let not_started = large_world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    let (_, t) = gated_whole(&not_started, Duration::ZERO, Cancel::default());
    assert_ci_not_consulted(&not_started, &t);

    let bad_json = large_world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    tool(bad_json.tools.path(), "cargo", "echo not-json");
    let (_, t) = gated_whole(&bad_json, Duration::from_secs(30), Cancel::default());
    assert_ci_not_consulted(&bad_json, &t);
}

#[test]
fn timed_out_metadata_on_large_workspace_audit_does_not_consult_ci() {
    let w = large_world(
        &runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
        FMT_GREEN,
    );
    tool(w.tools.path(), "cargo", HANGS);
    let (_, t) = gated_whole(&w, Duration::from_secs(1), Cancel::default());
    assert_ci_not_consulted(&w, &t);
}

/// A repo with two independent Cargo packages (`a/` and `b/`), a confirmed CI map, and red CI.
fn two_package_world() -> World {
    let repo = tempfile::tempdir().unwrap();
    let top = repo.path();
    git(top, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(top.join(".github/workflows")).unwrap();
    std::fs::write(top.join(WF), MAPPED).unwrap();
    for name in ["a", "b"] {
        let dir = top.join(name);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
    }
    git(top, &["add", "."]);
    git(top, &["commit", "-qm", "init"]);
    for name in ["a", "b"] {
        std::fs::write(
            top.join(name).join("src/lib.rs"),
            "pub fn f() -> u8 { 1 }\n",
        )
        .unwrap();
    }
    git(top, &["add", "."]);
    git(top, &["commit", "-qm", "change"]);
    let (tools, projects) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tool(tools.path(), "gh", GH);
    std::fs::write(
        tools.path().join("runs.json"),
        runs(&[
            ("clippy", "completed", "failure"),
            ("tests", "completed", "failure"),
        ]),
    )
    .unwrap();
    std::fs::write(tools.path().join("status.json"), FMT_GREEN).unwrap();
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

#[test]
fn multi_package_sticky_unbuilt_does_not_consult_ci_after_timeout_or_cancel() {
    let tracks = [Track::new(
        "rust",
        vec!["a/src/lib.rs".into(), "b/src/lib.rs".into()],
    )];

    // Package a exits non-zero without compiler errors (setting acc.unbuilt = true), then
    // package b exhausts the time budget: from_ci must not run or spawn git.
    let timed = two_package_world();
    tool(
        timed.tools.path(),
        "cargo",
        &format!(
            r#"case "$*" in
  *a/Cargo.toml*) echo 'error: no token' >&2; exit 101 ;;
  *) {HANGS} ;;
esac"#
        ),
    );
    let setup = GateSetup {
        budget: Duration::from_secs(1),
        path: Some(timed.tools.path().as_os_str().to_owned()),
        scope: None,
        projects: Some(timed.projects.path().to_owned()),
        locked: false,
        cancel: Cancel::default(),
    };
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, _) = run(
        timed.repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &tracks,
        &setup,
        run_dir.path(),
    );
    let t = &gate.tracks[0];
    assert!(t.provenance.contains(": timed out"), "{t:?}");
    assert_ci_not_consulted(&timed, t);

    // Package a sets acc.unbuilt = true, then cancel fires while package b runs: from_ci must
    // not run or spawn git.
    let cancelled = two_package_world();
    let marker = cancelled.tools.path().join("in-b");
    tool(
        cancelled.tools.path(),
        "cargo",
        &format!(
            r#"case "$*" in
  *a/Cargo.toml*) echo 'error: no token' >&2; exit 101 ;;
  *) : > '{}'; {HANGS} ;;
esac"#,
            marker.display()
        ),
    );
    let cancel = Cancel::default();
    let stop = cancel.clone();
    let waiter = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while !marker.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        stop.cancel();
    });
    let setup = GateSetup {
        budget: Duration::from_secs(30),
        path: Some(cancelled.tools.path().as_os_str().to_owned()),
        scope: None,
        projects: Some(cancelled.projects.path().to_owned()),
        locked: false,
        cancel,
    };
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, _) = run(
        cancelled.repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &tracks,
        &setup,
        run_dir.path(),
    );
    waiter.join().unwrap();
    let t = &gate.tracks[0];
    assert!(
        t.notes.iter().any(|n| n.contains(crate::cancel::STOPPED)),
        "{t:?}"
    );
    assert_ci_not_consulted(&cancelled, t);
}

#[test]
fn devshell_failure_consults_ci_but_timeout_and_cancel_do_not() {
    fn flake_world(check_runs: &[(&str, &str, &str)]) -> World {
        let w = world(&runs(check_runs), FMT_GREEN);
        std::fs::write(w.repo.path().join("flake.nix"), "{ }\n").unwrap();
        git(w.repo.path(), &["add", "flake.nix"]);
        git(w.repo.path(), &["commit", "-qm", "flake"]);
        w
    }

    // A genuinely broken dev shell (exit 1) consults CI and blocks on red CI.
    let broken = flake_world(&[
        ("clippy", "completed", "failure"),
        ("tests", "completed", "success"),
    ]);
    tool(
        broken.tools.path(),
        "nix",
        r#"case "$*" in
  *" eval "*) echo true ;;
  *" develop "*) echo 'error: builder failed' >&2; exit 1 ;;
esac"#,
    );
    let (gate, t) = gated(&broken);
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert_eq!(gate.exit().unwrap().verdict, "Block");

    // A dev shell whose entry times out at ENTRY_MAX (1s in test) while 29s of gate budget still
    // remain (can_start() == true) must not consult CI — reverting rust.rs's `acc.unbuilt = unbuilt`
    // or devshell's `fault_unbuilt` would consult red CI and fail this test.
    let timed = flake_world(&[
        ("clippy", "completed", "failure"),
        ("tests", "completed", "failure"),
    ]);
    tool(
        timed.tools.path(),
        "nix",
        &format!(
            r#"case "$*" in
  *" eval "*) echo true ;;
  *" develop "*) {HANGS} ;;
esac"#
        ),
    );
    let (_, t) = gated_with(&timed, Duration::from_secs(30), Cancel::default());
    assert!(t.provenance.contains(": timed out"), "{t:?}");
    assert_ci_not_consulted(&timed, &t);

    // A dev shell whose entry is cancelled after eval succeeds must not consult CI.
    let cancelled = flake_world(&[
        ("clippy", "completed", "failure"),
        ("tests", "completed", "failure"),
    ]);
    let marker = cancelled.tools.path().join("in-develop");
    tool(
        cancelled.tools.path(),
        "nix",
        &format!(
            r#"case "$*" in
  *" eval "*) echo true ;;
  *" develop "*) : > '{}'; {HANGS} ;;
esac"#,
            marker.display()
        ),
    );
    let cancel = Cancel::default();
    let stop = cancel.clone();
    let waiter = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while !marker.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        stop.cancel();
    });
    let (_, t) = gated_with(&cancelled, Duration::from_secs(30), cancel);
    waiter.join().unwrap();
    assert!(
        t.notes.iter().any(|n| n.contains(crate::cancel::STOPPED)),
        "{t:?}"
    );
    assert_ci_not_consulted(&cancelled, &t);
}

#[test]
fn devshell_probe_and_sysroot_timeouts_with_remaining_budget_do_not_consult_ci() {
    fn flake_world() -> World {
        let w = world(
            &runs(&[
                ("clippy", "completed", "failure"),
                ("tests", "completed", "failure"),
            ]),
            FMT_GREEN,
        );
        std::fs::write(w.repo.path().join("flake.nix"), "{ }\n").unwrap();
        git(w.repo.path(), &["add", "flake.nix"]);
        git(w.repo.path(), &["commit", "-qm", "flake"]);
        w
    }

    // `nix eval .#devShells` hits PROBE_MAX (1s in test) while 29s remain and host has no cargo:
    // must stop without falling back to host cargo or consulting red CI.
    let probe_timed = flake_world();
    std::fs::remove_file(probe_timed.tools.path().join("cargo")).unwrap();
    tool(probe_timed.tools.path(), "nix", HANGS);
    let (_, t) = gated_with(&probe_timed, Duration::from_secs(30), Cancel::default());
    assert!(t.notes.iter().any(|n| n.contains("timed out")), "{t:?}");
    assert_ci_not_consulted(&probe_timed, &t);

    // `nix eval .#devShells` cancelled before starting: must not fall back or consult CI.
    let probe_cancelled = flake_world();
    std::fs::remove_file(probe_cancelled.tools.path().join("cargo")).unwrap();
    tool(probe_cancelled.tools.path(), "nix", "echo true");
    let cancel = Cancel::default();
    cancel.cancel();
    let (_, t) = gated_with(&probe_cancelled, Duration::from_secs(30), cancel);
    assert!(
        t.provenance.contains("`nix eval .#devShells`: stopped")
            && !t.notes.iter().any(|n| n.contains("ran outside it")),
        "{t:?}"
    );
    assert_ci_not_consulted(&probe_cancelled, &t);

    // Non-cancelled unstartable `nix` still falls back outside the dev shell to host cargo.
    let probe_broken = flake_world();
    std::fs::write(probe_broken.tools.path().join("nix"), "not a program").unwrap();
    tool(probe_broken.tools.path(), "cargo", "exit 0");
    let (_, t) = gated_with(&probe_broken, Duration::from_secs(30), Cancel::default());
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert!(
        t.notes.iter().any(|n| n.contains("ran outside it")),
        "{t:?}"
    );

    // Sysroot probe (`clippy-driver --print sysroot` and `rustc --print sysroot`) hitting
    // ENTRY_MAX (1s in test) while 29s remain must keep Fault::Ran and not consult red CI.
    for hanging in ["clippy-driver", "rustc"] {
        let sysroot_timed = flake_world();
        tool(
            sysroot_timed.tools.path(),
            "nix",
            &format!(
                r#"case "$*" in
  *" eval "*) echo true ;;
  *" clippy --version"*) echo 'clippy 0.1.99' ;;
  *" {hanging} --print sysroot"*) {HANGS} ;;
  *" --print sysroot"*) echo /nix/store/r-rustc ;;
esac"#
            ),
        );
        let (_, t) = gated_with(&sysroot_timed, Duration::from_secs(30), Cancel::default());
        assert!(t.provenance.contains(": timed out"), "{hanging}: {t:?}");
        assert_ci_not_consulted(&sysroot_timed, &t);
    }

    // `nix eval` spends enough of a 1.5s budget that `nix develop` gets Ran::NotStarted: must not
    // consult CI.
    let budget_spent = flake_world();
    tool(
        budget_spent.tools.path(),
        "nix",
        r#"case "$*" in
  *" eval "*) /bin/sleep 0.7; echo true ;;
  *" develop "*) echo 'error: builder failed' >&2; exit 1 ;;
esac"#,
    );
    let (_, t) = gated_with(
        &budget_spent,
        Duration::from_millis(1200),
        Cancel::default(),
    );
    assert!(t.notes.iter().any(|n| n.contains("did not start")), "{t:?}");
    assert_ci_not_consulted(&budget_spent, &t);
}

#[test]
fn ci_git_returns_none_without_spawning_when_cancelled() {
    let w = world(&runs(&[]), FMT_GREEN);
    let cancel = Cancel::default();
    cancel.cancel();
    let run_dir = tempfile::tempdir().unwrap();
    let runner = super::runner::Runner::new(
        Duration::from_secs(30),
        Some(w.tools.path().as_os_str().to_owned()),
        run_dir.path().join("gate"),
    )
    .stopped_by(cancel);
    let lines = super::lines::Lines::default();
    let cx = super::check::Cx {
        runner: &runner,
        top: w.repo.path(),
        files: &[],
        lines: &lines,
        profile: "rust",
        scope: None,
        projects: Some(w.projects.path()),
        locked: false,
        over: super::check::Over::Change,
    };
    assert_eq!(super::ci::ci_git(&cx, &["rev-parse", "HEAD"]), Ok(None));
}

#[test]
fn ci_git_stops_silently_on_mid_call_cancel_and_budget_expiry_and_surfaces_git_errors() {
    let w = world(&runs(&[]), FMT_GREEN);
    let lines = super::lines::Lines::default();
    let run_with = |budget: Duration, cancel: Cancel, args: &[&str]| {
        let run_dir = tempfile::tempdir().unwrap();
        let runner = super::runner::Runner::new(
            budget,
            Some(w.tools.path().as_os_str().to_owned()),
            run_dir.path().join("gate"),
        )
        .stopped_by(cancel);
        let cx = super::check::Cx {
            runner: &runner,
            top: w.repo.path(),
            files: &[],
            lines: &lines,
            profile: "rust",
            scope: None,
            projects: Some(w.projects.path()),
            locked: false,
            over: super::check::Over::Change,
        };
        super::ci::ci_git(&cx, args)
    };

    // Normal git failure while neither cancelled nor expired still returns Err.
    let err = run_with(
        Duration::from_secs(30),
        Cancel::default(),
        &["rev-parse", "--verify", "refs/heads/no-such-branch"],
    )
    .unwrap_err();
    assert!(err.contains("git failed"), "{err}");

    // Mid-call cancellation while budget remains returns Ok(None).
    let cancel_marker = w.tools.path().join("in-git-cancel");
    let cancel = Cancel::default();
    let stop = cancel.clone();
    let watch = cancel_marker.clone();
    let waiter = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while !watch.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        stop.cancel();
    });
    let alias = format!(
        "alias.slow=!sh -c ': > \"{}\"; {HANGS}'",
        cancel_marker.display()
    );
    let cancelled = run_with(Duration::from_secs(30), cancel, &["-c", &alias, "slow"]);
    waiter.join().unwrap();
    assert!(
        cancel_marker.exists(),
        "git must have started before cancel"
    );
    assert_eq!(cancelled, Ok(None));

    // Mid-call budget expiry without cancellation returns Ok(None).
    let expiry_marker = w.tools.path().join("in-git-expiry");
    let alias = format!(
        "alias.slow=!sh -c ': > \"{}\"; {HANGS}'",
        expiry_marker.display()
    );
    let expired = run_with(
        Duration::from_secs(1),
        Cancel::default(),
        &["-c", &alias, "slow"],
    );
    assert!(
        expiry_marker.exists(),
        "git must have started before expiry"
    );
    assert_eq!(expired, Ok(None));
}

#[test]
fn from_ci_notes_gh_budget_timeout_but_stays_silent_on_gh_cancel() {
    // When gh exhausts the gate budget, from_ci still emits its diagnostic note.
    let timed = world(&runs(&[]), FMT_GREEN);
    std::fs::remove_file(timed.tools.path().join("cargo")).unwrap();
    tool(timed.tools.path(), "gh", HANGS);
    let (_, t) = gated_with(&timed, Duration::from_secs(1), Cancel::default());
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(
        t.notes
            .iter()
            .any(|n| n.contains("CI was not read") && n.contains("time budget")),
        "{t:?}"
    );

    // When gh is cancelled mid-call, from_ci suppresses the note.
    let cancelled = world(&runs(&[]), FMT_GREEN);
    std::fs::remove_file(cancelled.tools.path().join("cargo")).unwrap();
    let marker = cancelled.tools.path().join("in-gh");
    tool(
        cancelled.tools.path(),
        "gh",
        &format!(": > '{}'; {HANGS}", marker.display()),
    );
    let cancel = Cancel::default();
    let stop = cancel.clone();
    let watch = marker.clone();
    let waiter = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while !watch.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        stop.cancel();
    });
    let (_, t) = gated_with(&cancelled, Duration::from_secs(30), cancel);
    waiter.join().unwrap();
    assert!(marker.exists(), "gh must have started before cancel");
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(
        !t.notes.iter().any(|n| n.contains("CI was not read")),
        "cancelled gh must not emit a CI note: {t:?}"
    );
}
