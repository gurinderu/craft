//! Which clippy runs a whole scope's packages take by the workspace each belongs to: a root that
//! is a package and a workspace both is linted, and two workspaces each get a run of their own.

use std::path::Path;
use std::time::Duration;

use super::tests::{git, setup, tool};
use super::{Status, run_whole};
use crate::state::Track;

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

/// A `cargo` that logs each call and reports each of `manifests` of `top` checked.
fn cargo(tools: &Path, top: &Path, manifests: &[&str]) -> std::path::PathBuf {
    let log = tools.join("cargo.log");
    let lines: String = manifests
        .iter()
        .map(|m| {
            format!(
                "printf '%s\\n' '{{\"reason\":\"compiler-artifact\",\"manifest_path\":\"{}\"}}'\n",
                top.join(m).display()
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

#[test]
fn a_root_that_is_a_package_and_a_workspace_both_is_linted_as_the_workspace() {
    let r = repo(&[
        ("Cargo.toml", "[package]\nname = \"top\"\n\n[workspace]\n"),
        ("src/lib.rs", "pub fn f() {}\n"),
    ]);
    let tools = tempfile::tempdir().unwrap();
    let log = cargo(tools.path(), r.path(), &["Cargo.toml"]);
    let tracks = [Track::new("rust", vec!["src/lib.rs".into()])];
    let at = setup(tools.path(), Duration::from_secs(30));
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, _) = run_whole(r.path(), (&tracks, true), &at, run_dir.path());
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    let calls = std::fs::read_to_string(log).unwrap();
    assert!(
        calls.starts_with("clippy --manifest-path Cargo.toml --workspace "),
        "{calls}"
    );
}

#[test]
fn two_workspaces_each_get_a_clippy_run_naming_their_own_packages() {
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
    let log = cargo(
        tools.path(),
        r.path(),
        &["one/a/Cargo.toml", "two/b/Cargo.toml"],
    );
    let files = vec!["one/a/src/lib.rs".into(), "two/b/src/lib.rs".into()];
    let at = setup(tools.path(), Duration::from_secs(30));
    let run_dir = tempfile::tempdir().unwrap();
    let (gate, _) = run_whole(
        r.path(),
        (&[Track::new("rust", files)], false),
        &at,
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    let calls = std::fs::read_to_string(log).unwrap();
    let gated: Vec<&str> = calls.lines().filter(|l| !l.contains("pedantic")).collect();
    assert_eq!(
        gated,
        [
            "clippy --manifest-path one/Cargo.toml -p a --all-targets --message-format=json",
            "clippy --manifest-path two/Cargo.toml -p b --all-targets --message-format=json",
        ],
        "{calls}"
    );
}
