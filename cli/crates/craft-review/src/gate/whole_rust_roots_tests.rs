//! Which clippy runs a whole scope's packages take by the workspace cargo says each belongs to: a
//! root that is a package and a workspace both is linted as the workspace, two workspaces each get
//! a run of their own, and a top reached through a symlink, as macOS's `/var` is, reads cargo's
//! resolved paths as its own.

use std::time::Duration;

use super::tests::{git, setup};
use super::whole_rust_tests::{cargo, clippy_runs, crates, files, members, workspace};
use super::{Status, run_whole};
use crate::state::Track;

const JSON: &str = " --all-targets --message-format=json";

/// A repository holding `files`, each `(path, text)`, in one commit.
fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    for (path, text) in files {
        let at = d.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    dir
}

fn pair(m: &str, n: &str) -> (String, String) {
    (m.to_owned(), n.to_owned())
}

#[test]
fn a_root_that_is_a_package_and_a_workspace_both_is_linted_as_the_workspace() {
    let r = repo(&[
        ("Cargo.toml", "[package]\nname = \"top\"\n\n[workspace]\n"),
        ("src/lib.rs", "pub fn f() {}\n"),
    ]);
    let tools = tempfile::tempdir().unwrap();
    let log = cargo(tools.path());
    members(
        tools.path(),
        r.path(),
        "Cargo.toml",
        &[pair("Cargo.toml", "top")],
    );
    let tracks = [Track::new("rust", vec!["src/lib.rs".into()])];
    let at = setup(tools.path(), Duration::from_secs(30));
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, _) = run_whole(r.path(), (&tracks, true), &at, run_dir.path());
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    assert_eq!(
        clippy_runs(&log),
        [format!(
            "clippy --manifest-path Cargo.toml --workspace{JSON}"
        )]
    );
}

#[test]
fn two_workspaces_each_get_a_clippy_run_naming_their_own_members() {
    let ws = "[workspace]\nmembers = [\"*\"]\n";
    let r = repo(&[
        ("one/Cargo.toml", ws),
        ("one/a/Cargo.toml", "[package]\nname = \"a\"\n"),
        ("one/a/src/lib.rs", "pub fn f() {}\n"),
        ("two/Cargo.toml", ws),
        ("two/b/Cargo.toml", "[package]\nname = \"b\"\n"),
        ("two/b/src/lib.rs", "pub fn f() {}\n"),
    ]);
    let tools = tempfile::tempdir().unwrap();
    let log = cargo(tools.path());
    members(
        tools.path(),
        r.path(),
        "one/Cargo.toml",
        &[pair("one/a/Cargo.toml", "a")],
    );
    members(
        tools.path(),
        r.path(),
        "two/Cargo.toml",
        &[pair("two/b/Cargo.toml", "b")],
    );
    let files = vec!["one/a/src/lib.rs".into(), "two/b/src/lib.rs".into()];
    let at = setup(tools.path(), Duration::from_secs(30));
    let run_dir = tempfile::tempdir().unwrap();
    let tracks = [Track::new("rust", files)];
    let (gate, _) = run_whole(r.path(), (&tracks, false), &at, run_dir.path());
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    assert_eq!(
        clippy_runs(&log),
        [
            format!("clippy --manifest-path one/Cargo.toml -p a{JSON}"),
            format!("clippy --manifest-path two/Cargo.toml -p b{JSON}"),
        ]
    );
}

#[cfg(unix)]
#[test]
fn a_top_reached_through_a_symlink_reads_cargos_resolved_paths_as_its_own() {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let link = tempfile::tempdir().unwrap();
    let via = link.path().join("checkout");
    std::os::unix::fs::symlink(repo.path(), &via).unwrap();
    let log = cargo(tools.path());
    members(tools.path(), repo.path(), "Cargo.toml", &crates(&[]));
    let at = setup(tools.path(), Duration::from_secs(30));
    let tracks = [Track::new("rust", files())];
    let (gate, _) = run_whole(&via, (&tracks, true), &at, run_dir.path());
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert!(t.unanswered.is_empty(), "{t:?}");
    assert_eq!(
        clippy_runs(&log),
        [format!(
            "clippy --manifest-path Cargo.toml --workspace{JSON}"
        )]
    );
}
