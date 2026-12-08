//! The changed members of two workspaces, each workspace's in its own run (realm @nick/craft,
//! node #898).

use std::time::Duration;

use super::tests::{git, setup};
use super::whole_rust_tests::{cargo, members};
use super::workspaces_tests::{JSON, calls, clippy_runs_of};
use super::{Status, run};
use crate::state::Track;

/// Two virtual workspaces `a/` and `b/`, each of two crates the second commit adds.
fn two_workspaces() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    for w in ["a", "b"] {
        std::fs::create_dir_all(d.join(w)).unwrap();
        std::fs::write(
            d.join(format!("{w}/Cargo.toml")),
            "[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    for w in ["a", "b"] {
        for i in 0..2 {
            let c = d.join(format!("{w}/crates/{w}{i}"));
            std::fs::create_dir_all(c.join("src")).unwrap();
            std::fs::write(
                c.join("Cargo.toml"),
                format!("[package]\nname = \"{w}{i}\"\n"),
            )
            .unwrap();
            std::fs::write(c.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
        }
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: crates"]);
    dir
}

#[test]
fn the_members_of_each_workspace_go_to_that_workspaces_own_run() {
    let (repo, tools, run_dir) = (
        two_workspaces(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path());
    let mut changed = Vec::new();
    for w in ["a", "b"] {
        let of: Vec<(String, String)> = (0..2)
            .map(|i| (format!("{w}/crates/{w}{i}/Cargo.toml"), format!("{w}{i}")))
            .collect();
        members(tools.path(), repo.path(), &format!("{w}/Cargo.toml"), &of);
        changed.extend((0..2).map(|i| format!("{w}/crates/{w}{i}/src/lib.rs")));
    }
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        repo.path(),
        "HEAD~1",
        &[Track::new("rust", changed)],
        &at,
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    let calls = calls(&log);
    assert_eq!(
        clippy_runs_of(&calls),
        [
            format!("clippy --manifest-path a/Cargo.toml -p a0 -p a1{JSON}"),
            format!("clippy --manifest-path b/Cargo.toml -p b0 -p b1{JSON}"),
        ]
    );
}
