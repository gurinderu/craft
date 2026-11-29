//! The gate over a whole scope: every line of its files counts as changed, so a diagnostic a
//! review's gate leaves as pre-existing debt is a seed, and a red check stays red.

use std::time::Duration;

use super::tests::{repo, setup, tool};
use super::{Status, run, run_whole};
use crate::state::Track;

/// statix reporting one lint on line 1 of `flake.nix`, which the repository's first commit holds,
/// and nothing on any other file; deadnix finding nothing.
fn linters(dir: &std::path::Path) {
    tool(dir, "nix", "exit 0");
    tool(
        dir,
        "statix",
        r#"case "$*" in *"-- flake.nix") ;; *) exit 0 ;; esac
printf '%s' '{"file":"flake.nix","report":[{"note":"Empty pattern","code":10,"severity":"Warn","diagnostics":[{"at":{"from":{"line":1,"column":1}},"message":"Found empty pattern in function argument"}]}]}'; exit 1"#,
    );
    tool(dir, "deadnix", "exit 0");
}

fn both() -> Vec<Track> {
    vec![Track::new("nix", vec!["flake.nix".into(), "a.nix".into()])]
}

#[test]
fn a_diagnostic_on_a_line_no_change_touched_is_a_seed_of_the_whole_scope_and_of_no_review() {
    let (repo, tools, run_dir) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    linters(tools.path());
    let at = setup(tools.path(), Duration::from_secs(30));
    let (reviewed, none) = run(repo.path(), "HEAD~1", &both(), &at, run_dir.path());
    assert_eq!(
        (reviewed.tracks[0].status, none.len()),
        (Status::Pass, 0),
        "{reviewed:?}"
    );
    let (whole, seeds) = run_whole(repo.path(), &both(), &at, run_dir.path());
    let t = &whole.tracks[0];
    assert_eq!((t.status, t.seeds), (Status::Pass, 1), "{t:?}");
    let s = &seeds[0];
    assert_eq!(
        (
            s["file"].as_str(),
            s["line"].as_u64(),
            s["toolRule"].as_str()
        ),
        (Some("flake.nix"), Some(1), Some("W10"))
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
    let (gate, _) = run_whole(repo.path(), &both(), &at, run_dir.path());
    assert_eq!(gate.tracks[0].status, Status::Fail, "{gate:?}");
    assert_eq!(gate.exit().unwrap().verdict, "Block");
    let general = vec![Track::new("general", vec!["a.py".into()])];
    let (gate, seeds) = run_whole(repo.path(), &general, &at, run_dir.path());
    assert!(gate.tracks.is_empty() && seeds.is_empty(), "{gate:?}");
}
