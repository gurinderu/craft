//! The bound on linting package by package the packages of workspaces cargo gave no member list
//! of: six packages in all, over every such workspace of the run, past which none is linted and the
//! first five are named, the rest counted.

use std::time::Duration;

use super::tests::{git, setup};
use super::whole_rust::unlinted::named;
use super::whole_rust_meta_tests::{first, gated};
use super::whole_rust_tests::{cargo, clippy_runs};
use super::{Status, run_whole};
use crate::state::Track;

#[test]
fn a_workspace_whose_members_cannot_be_read_is_linted_one_by_one_up_to_six_packages() {
    let (gate, runs) = gated(first(6), |_, _| {});
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert_eq!(runs.len(), 6, "{runs:?}");
    assert!(
        runs.iter()
            .all(|r| r.starts_with("clippy --manifest-path crates/c") && !r.contains(" -p ")),
        "{runs:?}"
    );
    assert!(
        t.notes.iter().any(|n| n.contains(
            "`cargo metadata --manifest-path Cargo.toml` failed: which packages its workspace holds is unknown, so each of them is linted by its own manifest"
        )),
        "{t:?}"
    );
}

#[test]
fn past_six_packages_none_is_linted_one_by_one_and_the_first_five_are_named_not_linted() {
    let (gate, runs) = gated(first(7), |_, _| {});
    let t = &gate.tracks[0];
    assert!(runs.is_empty(), "{runs:?}");
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    let five: Vec<String> = (0..5).map(|i| format!("crates/c{i}/Cargo.toml")).collect();
    assert_eq!(
        t.unanswered,
        [format!(
            "clippy did not lint {} and 2 more",
            five.join(", ")
        )]
    );
    assert!(
        t.notes.iter().any(|n| n.contains(
            "and with the other workspaces cargo gave no member list of its 7 package(s) make 7, past the 6 the gate lints one by one, so none of them was linted"
        )),
        "{t:?}"
    );
}

#[test]
fn the_names_of_packages_not_linted_are_cut_at_five_and_the_rest_counted() {
    let of = |n: usize| (0..n).map(|i| format!("p{i}")).collect::<Vec<_>>();
    assert_eq!(named(&of(5)), "p0, p1, p2, p3, p4");
    assert_eq!(named(&of(6)), "p0, p1, p2, p3, p4 and 1 more");
}

/// Two workspaces, `one/` and `two/`, holding `a` and `b` crates, cargo listing the members of
/// neither: the gate over all of them and its clippy runs.
fn two(a: usize, b: usize) -> (super::Track, Vec<String>) {
    let (repo, tools, run_dir) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let d = repo.path();
    git(d, &["init", "-q", "-b", "main"]);
    let mut files = Vec::new();
    for (ws, n) in [("one", a), ("two", b)] {
        std::fs::create_dir_all(d.join(ws)).unwrap();
        std::fs::write(
            d.join(ws).join("Cargo.toml"),
            "[workspace]\nmembers = [\"*\"]\n",
        )
        .unwrap();
        for i in 0..n {
            let c = d.join(format!("{ws}/c{i}"));
            std::fs::create_dir_all(c.join("src")).unwrap();
            std::fs::write(
                c.join("Cargo.toml"),
                format!("[package]\nname = \"{ws}{i}\"\n"),
            )
            .unwrap();
            std::fs::write(c.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
            files.push(format!("{ws}/c{i}/src/lib.rs"));
        }
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    let log = cargo(tools.path());
    let at = setup(tools.path(), Duration::from_secs(30));
    let tracks = [Track::new("rust", files)];
    let (gate, _) = run_whole(d, (&tracks, false), &at, run_dir.path());
    (gate.tracks[0].clone(), clippy_runs(&log))
}

#[test]
fn the_bound_counts_the_packages_of_every_workspace_with_no_member_list_together() {
    let (t, runs) = two(4, 4);
    assert!(
        runs.is_empty(),
        "eight packages in all are past six: {runs:?}"
    );
    assert_eq!(t.status, Status::Unknown, "{t:?}");
    assert!(
        t.notes
            .iter()
            .filter(|n| n.contains("make 8, past the 6"))
            .count()
            == 2,
        "each workspace says why: {t:?}"
    );
    let (t, runs) = two(3, 3);
    assert_eq!(runs.len(), 6, "{runs:?}");
    assert_eq!(t.status, Status::Pass, "{t:?}");
}
