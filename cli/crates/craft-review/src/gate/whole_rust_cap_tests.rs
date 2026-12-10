//! How many packages a gate lints: a whole scope's every one, however many, one run per package
//! of no workspace; a review's change at most six runs, the rest named — one run each where cargo
//! lists no members of their workspace (the members it lists go to one run: `workspaces_tests.rs`).

use std::time::Duration;

use super::tests::setup;
use super::whole_rust_tests::{PACKAGES, cargo, clippy_runs, crates, files, members, workspace};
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
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &tracks,
        &at,
        run_dir.path(),
    );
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
    // A package no lint run covered is not judged clean (realm @nick/craft, node #910).
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert_eq!(
        t.unanswered,
        [
            "clippy did not lint crates/c6/Cargo.toml, crates/c7/Cargo.toml: past the 6 runs a change's gate makes"
        ],
        "{t:?}"
    );
    assert!(
        t.notes.contains(&"clippy's runs were given 6 of the 8 packages to lint, the 6 runs a change's gate makes; not on: crates/c6/Cargo.toml, crates/c7/Cargo.toml".to_owned()),
        "{t:?}"
    );
    assert!(
        t.provenance
            .contains("clippy: 2 package(s) past the 6 runs, not linted"),
        "{t:?}"
    );
    assert!(
        t.provenance.contains("the pedantic and nursery pass"),
        "the runs that did go still get their pedantic pass: {t:?}"
    );
    assert!(t.checks_passed, "the runs that went passed: {t:?}");
    assert!(!gate.whole);
}

/// Seven runs, the first over two members of the workspace and six lone crates it excludes: the cap
/// keeps six runs, and its note counts the packages they hold, not the runs, so the one cut run
/// leaves one package unlinted of eight.
#[test]
fn a_reviews_change_past_six_runs_counts_the_packages_of_a_run_over_several() {
    let (repo, tools, run_dir) = (
        workspace(&[2, 3, 4, 5, 6, 7]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path());
    members(
        tools.path(),
        repo.path(),
        "Cargo.toml",
        &crates(&[2, 3, 4, 5, 6, 7]),
    );
    let changed: Vec<String> = (0..PACKAGES)
        .map(|i| format!("crates/c{i}/src/lib.rs"))
        .collect();
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", changed)],
        &at,
        run_dir.path(),
    );
    let runs = clippy_runs(&log);
    assert_eq!(runs.len(), 6, "{runs:?}");
    assert!(runs[0].contains(" -p c0 -p c1"), "{runs:?}");
    let t = &gate.tracks[0];
    assert!(
        t.notes.contains(
            &"clippy's runs were given 7 of the 8 packages to lint, the 6 runs a change's gate makes; not on: crates/c7/Cargo.toml"
                .to_owned()
        ),
        "{t:?}"
    );
    assert_eq!(t.status, Status::Unknown, "{t:?}");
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
        crate::git::Since::MergeBase("HEAD~1"),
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
            .any(|n| n.contains("clippy's runs were given")),
        "{t:?}"
    );
}

/// A dev shell that does not enter runs no clippy at all: past the cap or not, no package is named
/// as cut by it — every one is unbuilt, said as such.
#[test]
fn a_dev_shell_that_does_not_enter_names_no_package_past_the_cap() {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    std::fs::write(repo.path().join("flake.nix"), "{ }\n").unwrap();
    cargo(tools.path());
    super::tests::tool(
        tools.path(),
        "nix",
        r#"case "$*" in *" eval "*) echo true ;; *) echo 'error: builder failed' >&2; exit 1 ;; esac"#,
    );
    let tracks = [Track::new("rust", files().split_off(1))];
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &tracks,
        &at,
        run_dir.path(),
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(
        t.notes.iter().any(|n| n.contains("clippy did not run")),
        "the shell is what kept clippy off: {t:?}"
    );
    assert!(
        !t.unanswered.iter().any(|u| u.contains("past the 6 runs"))
            && !t.provenance.contains("not linted")
            && !t
                .notes
                .iter()
                .any(|n| n.contains("clippy's runs were given")),
        "{t:?}"
    );
}

/// With no cargo on the gate's PATH no clippy run starts: the cap's note says which packages its
/// runs were given, never that clippy ran on them.
#[test]
fn the_caps_note_does_not_say_clippy_ran_when_cargo_is_missing() {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let tracks = [Track::new("rust", files().split_off(1))];
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &tracks,
        &at,
        run_dir.path(),
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(!t.notes.iter().any(|n| n.contains("clippy ran")), "{t:?}");
    assert!(
        t.notes.contains(&"clippy's runs were given 6 of the 8 packages to lint, the 6 runs a change's gate makes; not on: crates/c6/Cargo.toml, crates/c7/Cargo.toml".to_owned()),
        "{t:?}"
    );
    // The cap's count names only the packages the cap left out, never as the only ones unlinted.
    assert!(
        t.provenance
            .contains("clippy: 2 package(s) past the 6 runs, not linted")
            && !t.provenance.contains("clippy: 2 package(s) not linted"),
        "{t:?}"
    );
    assert!(
        t.missing.contains(&"cargo".to_owned()) && t.provenance.contains("`: not installed"),
        "what kept the six runs from linting is named beside the cap: {t:?}"
    );
}
