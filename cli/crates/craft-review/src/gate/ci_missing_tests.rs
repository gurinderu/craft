//! CI lookup when cargo or cargo-clippy is missing (realm @nick/craft, node #487): a green mapped
//! CI check informs the report while the track stays unknown (capping Approve at Warning), a red
//! check blocks even when the local tool is missing, and a passed clippy beside a missing seed
//! tool (semgrep) never consults CI (node #743).

use super::ci_world::{FMT_GREEN, calls, gated, runs, short, world};
use super::tests::tool;
use super::{Status, unknown};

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
