//! How many packages a gate lints: a whole scope's every one, however many, one run per package
//! of no workspace; a review's change at most six runs, the rest named — one run each where cargo
//! lists no members of their workspace (the members it lists go to one run: `workspaces_tests.rs`).

use std::time::Duration;

use super::tests::setup;
use super::whole_rust_tests::{PACKAGES, cargo, files, workspace};
use super::{Status, run, run_whole};
use crate::state::Track;

#[test]
fn a_reviews_change_cargo_lists_no_members_of_lints_at_most_six_packages_and_names_the_rest() {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path());
    // The change: the crates the second commit added, the workspace's root unchanged.
    let tracks = [Track::new("rust", files().split_off(1))];
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(repo.path(), "HEAD~1", &tracks, &at, run_dir.path());
    let calls = std::fs::read_to_string(log).unwrap();
    let gated: Vec<&str> = calls
        .lines()
        .filter(|l| l.starts_with("clippy") && !l.contains("clippy::pedantic"))
        .collect();
    assert_eq!(gated.len(), 6, "{calls}");
    assert!(
        gated
            .iter()
            .all(|l| l.starts_with("clippy --manifest-path crates/c") && !l.contains(" -p ")),
        "{calls}"
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert!(
        t.notes.contains(&"clippy ran on the first 6 of 8 changed packages; not on: crates/c6/Cargo.toml, crates/c7/Cargo.toml".to_owned()),
        "{t:?}"
    );
    assert!(!gate.whole);
}

#[test]
fn packages_of_no_workspace_are_each_linted_however_many_there_are() {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    // No workspace above them: each package is its own, linted by its own manifest.
    std::fs::remove_file(repo.path().join("Cargo.toml")).unwrap();
    let log = cargo(tools.path());
    let tracks = [Track::new("rust", files().split_off(1))];
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run_whole(repo.path(), (&tracks, true), &at, run_dir.path());
    let calls = std::fs::read_to_string(log).unwrap();
    let gated: Vec<&str> = calls
        .lines()
        .filter(|l| !l.contains("clippy::pedantic"))
        .collect();
    assert_eq!(gated.len(), PACKAGES, "{calls}");
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
}

#[test]
fn a_reviews_change_of_exactly_six_packages_lints_them_all_and_names_none_left_out() {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path());
    let six: Vec<String> = (0..6).map(|i| format!("crates/c{i}/src/lib.rs")).collect();
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        repo.path(),
        "HEAD~1",
        &[Track::new("rust", six)],
        &at,
        run_dir.path(),
    );
    let calls = std::fs::read_to_string(log).unwrap();
    assert_eq!(
        calls
            .lines()
            .filter(|l| l.starts_with("clippy") && !l.contains("pedantic"))
            .count(),
        6,
        "{calls}"
    );
    let t = &gate.tracks[0];
    assert!(
        !t.notes
            .iter()
            .any(|n| n.contains("clippy ran on the first")),
        "{t:?}"
    );
}
