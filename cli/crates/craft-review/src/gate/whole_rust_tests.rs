//! The Rust gate over a whole scope lints every package it took — in one run per workspace — and a
//! package no run reported on leaves the track unknown, named (how many it lints:
//! `whole_rust_cap_tests.rs`).

use std::path::Path;
use std::time::Duration;

use super::tests::{git, setup, tool};
use super::{Status, run_whole};
use crate::state::Track;

pub(super) const PACKAGES: usize = 8;

/// A virtual workspace whose first commit holds its root and whose second adds eight member crates.
pub(super) fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(
        d.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n",
    )
    .unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    for i in 0..PACKAGES {
        let c = d.join(format!("crates/c{i}"));
        std::fs::create_dir_all(c.join("src")).unwrap();
        std::fs::write(
            c.join("Cargo.toml"),
            format!("[package]\nname = \"c{i}\"\n"),
        )
        .unwrap();
        std::fs::write(c.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: crates"]);
    dir
}

/// The workspace's files: its root, and each crate's manifest and source.
pub(super) fn files() -> Vec<String> {
    let mut out = vec!["Cargo.toml".to_owned()];
    for i in 0..PACKAGES {
        out.push(format!("crates/c{i}/Cargo.toml"));
        out.push(format!("crates/c{i}/src/lib.rs"));
    }
    out
}

/// A `cargo` that logs each call and reports a checked artifact for each crate of `top` in
/// `reported`.
pub(super) fn cargo(tools: &Path, top: &Path, reported: &[usize]) -> std::path::PathBuf {
    let log = tools.join("cargo.log");
    let lines: String = reported
        .iter()
        .map(|i| {
            let m = top.join(format!("crates/c{i}/Cargo.toml"));
            format!(
                "printf '%s\\n' '{{\"reason\":\"compiler-artifact\",\"manifest_path\":\"{}\",\"fresh\":true}}'\n",
                m.display()
            )
        })
        .collect();
    tool(
        tools,
        "cargo",
        &format!("echo \"$*\" >> '{}'\n{lines}", log.display()),
    );
    log
}

fn whole(project: bool, reported: &[usize]) -> (super::Gate, String) {
    let (repo, tools, run_dir) = (
        workspace(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path(), repo.path(), reported);
    let tracks = [Track::new("rust", files())];
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run_whole(repo.path(), (&tracks, project), &at, run_dir.path());
    (gate, std::fs::read_to_string(log).unwrap_or_default())
}

#[test]
fn a_whole_project_lints_its_whole_workspace_in_one_run_and_passes_when_each_package_was_linted() {
    let every: Vec<usize> = (0..PACKAGES).collect();
    let (gate, calls) = whole(true, &every);
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    let clippy: Vec<&str> = calls
        .lines()
        .filter(|l| !l.contains("clippy::pedantic"))
        .collect();
    assert_eq!(
        clippy,
        ["clippy --manifest-path Cargo.toml --workspace --all-targets --message-format=json"],
        "{calls}"
    );
    assert!(!t.notes.iter().any(|n| n.contains("first 6")), "{t:?}");
    assert!(t.unanswered.is_empty(), "{t:?}");
}

#[test]
fn a_scope_of_several_paths_names_every_package_of_the_workspace_in_one_run() {
    let every: Vec<usize> = (0..PACKAGES).collect();
    let (gate, calls) = whole(false, &every);
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    let first = calls.lines().next().unwrap_or_default();
    let named: String = (0..PACKAGES).map(|i| format!(" -p c{i}")).collect();
    assert_eq!(
        first,
        format!("clippy --manifest-path Cargo.toml{named} --all-targets --message-format=json"),
        "{calls}"
    );
}

#[test]
fn a_package_no_clippy_run_reported_on_leaves_the_whole_track_unknown_and_named() {
    let (gate, _) = whole(true, &[0, 1, 2, 3, 4, 5, 7]);
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(!t.checks_passed, "{t:?}");
    assert_eq!(
        t.unanswered,
        ["clippy did not lint crates/c6/Cargo.toml"],
        "{t:?}"
    );
    let why = super::unknown::reason(&gate).unwrap();
    assert!(
        why.contains("clippy did not lint crates/c6/Cargo.toml"),
        "{why}"
    );
}

#[test]
fn a_manifest_reported_from_another_directory_is_no_package_of_the_scope_linted() {
    let (repo, tools, run_dir) = (
        workspace(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let elsewhere = tempfile::tempdir().unwrap();
    // c6 is reported only under another directory, with the same tail.
    let every: Vec<usize> = (0..PACKAGES).filter(|&i| i != 6).collect();
    cargo(tools.path(), repo.path(), &every);
    let other = elsewhere.path().join("crates/c6/Cargo.toml");
    let script = std::fs::read_to_string(tools.path().join("cargo")).unwrap();
    let more = format!(
        "printf '%s\\n' '{{\"reason\":\"compiler-artifact\",\"manifest_path\":\"{}\"}}'\n",
        other.display()
    );
    tool(
        tools.path(),
        "cargo",
        &format!("{}{more}", script.trim_start_matches("#!/bin/sh\n")),
    );
    let tracks = [Track::new("rust", files())];
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run_whole(repo.path(), (&tracks, true), &at, run_dir.path());
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert_eq!(t.unanswered, ["clippy did not lint crates/c6/Cargo.toml"]);
}
