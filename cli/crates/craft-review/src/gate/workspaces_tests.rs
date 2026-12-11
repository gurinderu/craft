//! A review's changed packages by workspace (realm @nick/craft, node #898): the changed members of
//! one workspace in one clippy run per pass, the whole workspace when its virtual root changed too,
//! a lone package by its own manifest with no metadata call.

use std::path::Path;
use std::time::Duration;

use super::tests::setup;
use super::whole_rust_tests::{PACKAGES, cargo, crates, files, members, workspace};
use super::{Gate, Status, run};
use crate::state::Track;

pub(super) const JSON: &str = " --all-targets --message-format=json";

/// The review's gate over [`workspace`]'s change `files`, its members listed by cargo when
/// `listed`: the gate and every call cargo had.
fn change(files: Vec<String>, listed: bool) -> (Gate, Vec<String>) {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path());
    if listed {
        members(tools.path(), repo.path(), "Cargo.toml", &crates(&[]));
    }
    let tracks = [Track::new("rust", files)];
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &tracks,
        &at,
        run_dir.path(),
    );
    (gate, calls(&log))
}

pub(super) fn calls(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn pedantic(calls: &[String]) -> Vec<&String> {
    calls
        .iter()
        .filter(|l| l.contains("clippy::pedantic"))
        .collect()
}

#[test]
fn the_changed_members_of_one_workspace_are_linted_in_one_run_per_pass() {
    let (gate, calls) = change(files().split_off(1), true);
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    let named: String = (0..PACKAGES).map(|i| format!(" -p c{i}")).collect();
    let runs = clippy_runs_of(&calls);
    assert_eq!(
        runs,
        [format!("clippy --manifest-path Cargo.toml{named}{JSON}")]
    );
    assert_eq!(pedantic(&calls).len(), 1, "{calls:?}");
    assert!(
        !t.notes
            .iter()
            .any(|n| n.contains("clippy's runs were given")),
        "none left out: {t:?}"
    );
    assert!(
        t.provenance
            .contains(&format!("on {PACKAGES} package(s): 0 seed(s)")),
        "the pedantic pass counts the packages its one run linted: {t:?}"
    );
}

#[test]
fn a_change_to_the_virtual_root_beside_its_members_lints_the_whole_workspace_once() {
    let (gate, calls) = change(files(), true);
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    assert_eq!(
        clippy_runs_of(&calls),
        [format!(
            "clippy --manifest-path Cargo.toml --workspace{JSON}"
        )]
    );
}

#[test]
fn a_change_to_the_virtual_root_alone_lints_the_whole_workspace() {
    let (gate, calls) = change(vec!["Cargo.toml".into()], true);
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    assert_eq!(
        clippy_runs_of(&calls),
        [format!(
            "clippy --manifest-path Cargo.toml --workspace{JSON}"
        )]
    );
}

#[test]
fn a_lone_changed_package_keeps_its_own_run_and_asks_cargo_for_no_member_list() {
    let (gate, calls) = change(vec!["crates/c3/src/lib.rs".into()], true);
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    assert_eq!(
        clippy_runs_of(&calls),
        [format!("clippy --manifest-path crates/c3/Cargo.toml{JSON}")]
    );
    assert!(
        !calls.iter().any(|c| c.starts_with("metadata")),
        "{calls:?}"
    );
}

#[test]
fn a_workspace_cargo_lists_no_members_of_is_linted_package_by_package_and_says_why() {
    let (gate, calls) = change(files().split_off(1), false);
    let t = &gate.tracks[0];
    assert_eq!(clippy_runs_of(&calls).len(), 6, "{calls:?}");
    assert!(
        t.notes.iter().any(|n| n.starts_with(
            "`cargo metadata --manifest-path Cargo.toml` failed: which packages its workspace holds is unknown"
        )),
        "{t:?}"
    );
}

/// The clippy runs among `calls`, the pedantic pass and `cargo metadata` aside.
pub(super) fn clippy_runs_of(calls: &[String]) -> Vec<&str> {
    calls
        .iter()
        .filter(|l| l.starts_with("clippy") && !l.contains("clippy::pedantic"))
        .map(String::as_str)
        .collect()
}

#[test]
fn two_changed_members_share_one_run_and_cargo_is_asked_for_the_list_once() {
    let (gate, calls) = change(
        vec!["crates/c0/src/lib.rs".into(), "crates/c1/src/lib.rs".into()],
        true,
    );
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    assert_eq!(
        clippy_runs_of(&calls),
        [format!(
            "clippy --manifest-path Cargo.toml -p c0 -p c1{JSON}"
        )]
    );
    let (_, calls) = change(files().split_off(1), true);
    let asked = calls.iter().filter(|c| c.starts_with("metadata")).count();
    assert_eq!(asked, 1, "one member list per workspace: {calls:?}");
}

/// A member's file listed before its virtual root's: the member's run is opened first, then turned
/// into the one run over the whole workspace, not a second run beside it.
#[test]
fn a_changed_member_listed_before_its_changed_virtual_root_still_makes_one_whole_run() {
    let (gate, calls) = change(
        vec!["crates/c0/src/lib.rs".into(), "Cargo.toml".into()],
        true,
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert_eq!(
        clippy_runs_of(&calls),
        [format!(
            "clippy --manifest-path Cargo.toml --workspace{JSON}"
        )]
    );
    assert!(
        t.provenance
            .contains(&format!("on {PACKAGES} package(s): 0 seed(s)")),
        "the whole workspace counted as linted: {t:?}"
    );
}

/// A workspace whose root is a package too: its changed root and members share the one run that
/// names each, the root by its own package name.
#[test]
fn a_changed_root_package_and_its_members_share_one_run_naming_each() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    super::tests::git(d, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(
        d.join("Cargo.toml"),
        "[package]\nname = \"root\"\n\n[workspace]\nmembers = [\"crates/*\"]\n",
    )
    .unwrap();
    std::fs::write(d.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
    super::tests::git(d, &["add", "."]);
    super::tests::git(d, &["commit", "-qm", "init"]);
    std::fs::write(d.join("src/lib.rs"), "pub fn g() {}\n").unwrap();
    for i in 0..2 {
        let c = d.join(format!("crates/c{i}"));
        std::fs::create_dir_all(c.join("src")).unwrap();
        std::fs::write(
            c.join("Cargo.toml"),
            format!("[package]\nname = \"c{i}\"\n"),
        )
        .unwrap();
        std::fs::write(c.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
    }
    super::tests::git(d, &["add", "."]);
    super::tests::git(d, &["commit", "-qm", "feat: crates"]);
    let (tools, run_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let log = cargo(tools.path());
    let mut of = vec![("Cargo.toml".to_owned(), "root".to_owned())];
    of.extend((0..2).map(|i| (format!("crates/c{i}/Cargo.toml"), format!("c{i}"))));
    members(tools.path(), d, "Cargo.toml", &of);
    let changed = ["src/lib.rs", "crates/c0/src/lib.rs", "crates/c1/src/lib.rs"]
        .map(String::from)
        .to_vec();
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        d,
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", changed)],
        &at,
        run_dir.path(),
    );
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert_eq!(
        clippy_runs_of(&calls(&log)),
        [format!(
            "clippy --manifest-path Cargo.toml -p root -p c0 -p c1{JSON}"
        )]
    );
}
