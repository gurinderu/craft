//! A package counts as linted only when a clippy run that selected it finished clean: not when
//! its own run failed, and not because another run built it as a path dependency on the way.

use std::time::Duration;

use super::tests::{git, setup};
use super::whole_rust_tests::{cargo, clippy_runs, crates, files, members, workspace};
use super::{Status, run_whole};
use crate::state::Track;

/// The whole-scope gate over a workspace beside `dep/`, a package it does not hold, every clippy
/// run printing what it built — each crate and `dep` —, the runs over the manifests in `fail`
/// failing: the track.
fn linted(fail: &[&str]) -> super::Track {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let d = repo.path();
    std::fs::create_dir_all(d.join("dep/src")).unwrap();
    std::fs::write(d.join("dep/Cargo.toml"), "[package]\nname = \"dep\"\n").unwrap();
    std::fs::write(d.join("dep/src/lib.rs"), "pub fn g() {}\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: dep"]);
    let log = cargo(tools.path());
    members(tools.path(), d, "Cargo.toml", &crates(&[]));
    let top = d.canonicalize().unwrap();
    let built: String = crates(&[])
        .iter()
        .map(|(m, _)| m.clone())
        .chain(["dep/Cargo.toml".to_owned()])
        .map(|m| {
            format!(
                "{{\"reason\":\"compiler-artifact\",\"manifest_path\":\"{}\"}}\n",
                top.join(m).display()
            )
        })
        .collect();
    std::fs::write(tools.path().join("artifacts"), built).unwrap();
    let keys: Vec<String> = fail.iter().map(|m| m.replace('/', "_")).collect();
    std::fs::write(tools.path().join("fail"), format!("{}\n", keys.join("\n"))).unwrap();
    let mut all = files();
    all.extend(["dep/Cargo.toml".into(), "dep/src/lib.rs".into()]);
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run_whole(d, (&[Track::new("rust", all)], true), &at, run_dir.path());
    assert_eq!(
        clippy_runs(&log).len(),
        2,
        "the workspace's run and dep's own"
    );
    gate.tracks[0].clone()
}

#[test]
fn a_path_dependency_another_run_built_is_not_linted_when_its_own_run_failed() {
    let t = linted(&["dep/Cargo.toml"]);
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert_eq!(
        t.unanswered,
        ["clippy did not lint dep/Cargo.toml"],
        "{t:?}"
    );
}

#[test]
fn the_packages_of_a_run_that_failed_are_not_linted_whatever_it_built() {
    let t = linted(&["Cargo.toml"]);
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    let five: Vec<String> = crates(&[]).into_iter().take(5).map(|(m, _)| m).collect();
    assert_eq!(
        t.unanswered,
        [format!(
            "clippy did not lint {} and 3 more",
            five.join(", ")
        )],
        "{t:?}"
    );
}
