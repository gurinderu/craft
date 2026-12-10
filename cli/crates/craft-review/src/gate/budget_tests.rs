//! The gate's one time budget (realm @nick/craft, node #898): semgrep runs beside the clippy runs,
//! so what they take is not its time; a tool the budget never let start is named so, with the runs
//! that spent it, and its signal stays unknown.

use std::time::Duration;

use super::tests::{nix_track, package, repo, setup, tool};
use super::{Status, run};
use crate::state::Track;

#[test]
fn semgrep_answers_while_a_clippy_run_takes_the_whole_budget() {
    let (repo, tools, run_dir) = (
        package(None),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    std::fs::create_dir(repo.path().join(".semgrep")).unwrap();
    // The gate's clippy run passes at once; its pedantic pass would run past any budget.
    tool(
        tools.path(),
        "cargo",
        r#"case "$*" in *clippy::pedantic*) while :; do :; done ;; esac"#,
    );
    tool(
        tools.path(),
        "semgrep",
        r#"printf '%s' '{"results":[],"errors":[],"paths":{"scanned":["src/lib.rs"]}}'"#,
    );
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", vec!["src/lib.rs".into()])],
        &setup(tools.path(), Duration::from_secs(2)),
        run_dir.path(),
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert!(t.unanswered.is_empty(), "{t:?}");
    assert!(
        t.provenance.ends_with(
            "`semgrep scan --json --metrics=off --quiet --config .semgrep`: 0 result(s)"
        ),
        "{t:?}"
    );
    assert!(
        t.notes
            .iter()
            .any(|n| n.contains("clippy::nursery` hit the gate's time budget")),
        "the pedantic pass is what the budget cut: {t:?}"
    );
}

#[test]
fn a_tool_the_budget_never_let_start_is_named_so_with_what_spent_it_and_stays_unknown() {
    let (repo, tools, run_dir) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    tool(tools.path(), "nix", "while :; do :; done");
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &nix_track(),
        &setup(tools.path(), Duration::from_secs(1)),
        run_dir.path(),
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    let spent = "did not start: the gate's 1s time budget was spent by `nix --extra-experimental-features nix-command flakes flake check --no-write-lock-file` (";
    assert_eq!(t.unanswered.len(), 2, "{t:?}");
    for (said, linter) in t.unanswered.iter().zip(["statix", "deadnix"]) {
        assert!(said.starts_with(&format!("{linter} {spent}")), "{said}");
    }
    assert!(
        t.provenance.contains(": not started"),
        "named not started in the provenance: {t:?}"
    );
    assert!(
        !t.notes.iter().any(|n| n.contains("after 0s")),
        "never a run cut after no time: {t:?}"
    );
}
