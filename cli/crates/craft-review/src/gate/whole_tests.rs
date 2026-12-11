//! The gate over a whole scope: every line of its files counts as changed, so a diagnostic a
//! review's gate leaves as pre-existing debt is a seed, and a red check stays red.

use std::time::Duration;

use super::tests::{git, repo, setup, tool};
use super::{Status, run, run_whole};
use crate::state::Track;

/// statix reporting one lint on line 3 of `old.nix`, which the repository's first commit holds,
/// and nothing on any other file; deadnix finding nothing.
fn linters(dir: &std::path::Path) {
    tool(dir, "nix", "exit 0");
    tool(
        dir,
        "statix",
        r#"case "$*" in *"-- old.nix") ;; *) exit 0 ;; esac
printf '%s' '{"file":"old.nix","report":[{"note":"Empty pattern","code":10,"severity":"Warn","diagnostics":[{"at":{"from":{"line":3,"column":1}},"message":"Found empty pattern in function argument"}]}]}'; exit 1"#,
    );
    tool(dir, "deadnix", "exit 0");
}

/// [`repo`] with `old.nix`, three lines long, in its first commit: no change touches it.
fn with_old() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("flake.nix"), "{ }\n").unwrap();
    std::fs::write(d.join("old.nix"), "{\n  x = 1;\n  f = { }: 1;\n}\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    std::fs::write(d.join("a.nix"), "{ }\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: a"]);
    dir
}

fn both() -> Vec<Track> {
    vec![Track::new(
        "nix",
        vec!["flake.nix".into(), "old.nix".into(), "a.nix".into()],
    )]
}

#[test]
fn a_diagnostic_on_a_line_no_change_touched_is_a_seed_of_the_whole_scope_and_of_no_review() {
    let (repo, tools, run_dir) = (
        with_old(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    linters(tools.path());
    let at = setup(tools.path(), Duration::from_secs(30));
    let (reviewed, none) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &both(),
        &at,
        run_dir.path(),
    );
    assert_eq!(
        (reviewed.tracks[0].status, none.len()),
        (Status::Pass, 0),
        "{reviewed:?}"
    );
    let (whole, seeds) = run_whole(repo.path(), (&both(), true), &at, run_dir.path());
    let t = &whole.tracks[0];
    assert_eq!((t.status, t.seeds), (Status::Pass, 1), "{t:?}");
    let s = &seeds[0];
    assert_eq!(
        (
            s["file"].as_str(),
            s["line"].as_u64(),
            s["toolRule"].as_str()
        ),
        (Some("old.nix"), Some(3), Some("W10"))
    );
    let why = s["why"].as_str().unwrap();
    assert!(why.contains("in the code audited whole"), "{why}");
    assert!(!why.contains("this change"), "{why}");
    assert!(whole.unread_lines.is_empty());
}

#[test]
fn a_red_check_over_the_whole_scope_blocks_and_a_scope_with_no_gated_profile_runs_nothing() {
    let (repo, tools, run_dir) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    linters(tools.path());
    tool(
        tools.path(),
        "nix",
        "echo 'error: attribute x missing' >&2; exit 1",
    );
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run_whole(repo.path(), (&both(), true), &at, run_dir.path());
    assert_eq!(gate.tracks[0].status, Status::Fail, "{gate:?}");
    assert_eq!(gate.exit().unwrap().verdict, "Block");
    let general = vec![Track::new("general", vec!["a.py".into()])];
    let (gate, seeds) = run_whole(repo.path(), (&general, true), &at, run_dir.path());
    assert!(gate.tracks.is_empty() && seeds.is_empty(), "{gate:?}");
}

#[test]
fn a_whole_scopes_gate_speaks_of_the_audit_and_a_reviews_as_it_always_did() {
    let (repo, tools, run_dir) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    linters(tools.path());
    tool(tools.path(), "nix", "echo 'error: x' >&2; exit 1");
    std::fs::remove_file(tools.path().join("deadnix")).unwrap();
    let at = setup(tools.path(), Duration::from_secs(30));
    let (whole, _) = run_whole(repo.path(), (&both(), true), &at, run_dir.path());
    let (change, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &both(),
        &at,
        run_dir.path(),
    );
    let exit = |g: &super::Gate| g.exit().unwrap().line;
    assert!(exit(&whole).ends_with("Fix the gate and start a new audit: no lens ran over it."));
    assert!(exit(&change).ends_with("Fix the gate before a semantic review is worthwhile."));
    let section = super::section(&whole);
    assert!(
        section.contains("(the audit went on without them): deadnix"),
        "{section}"
    );
    assert!(super::section(&change).contains("(the review went on without them): deadnix"));
    let off = super::Gate::not_asked_whole();
    assert!(
        off.whole && off.skipped.contains("the project's code"),
        "{off:?}"
    );
    assert!(
        super::Gate::not_asked()
            .skipped
            .contains("the branch's code")
    );
}
