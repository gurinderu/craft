//! The changed members of two workspaces, each workspace's in its own run (realm @nick/craft,
//! node #898).

use std::time::Duration;

use super::tests::{git, setup};
use super::whole_rust_tests::{cargo, crates, members, workspace};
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
        crate::git::Since::MergeBase("HEAD~1"),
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

/// The gate's track over [`workspace`]'s changed `c0` and `c1`, linted in one run that prints
/// `red`, each diagnostic `(manifest, file, message)`: a manifest named relative to the top is
/// made absolute, as cargo prints it, and an empty one is left out.
fn red_run(red: &[(&str, &str, &str)]) -> crate::gate::Track {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    cargo(tools.path());
    members(tools.path(), repo.path(), "Cargo.toml", &crates(&[]));
    let top = repo.path().canonicalize().unwrap();
    let lines: Vec<String> = red
        .iter()
        .map(|(manifest, file, message)| {
            let mut d = serde_json::json!({"reason": "compiler-message",
                "message": {"level": "error", "code": {"code": "E0425"}, "message": message,
                    "spans": [{"is_primary": true, "file_name": file, "line_start": 1}]}});
            if !manifest.is_empty() {
                let at = if manifest.starts_with('/') {
                    std::path::PathBuf::from(manifest)
                } else {
                    top.join(manifest)
                };
                d["manifest_path"] = serde_json::json!(at);
            }
            d.to_string()
        })
        .collect();
    std::fs::write(
        tools.path().join("red.json"),
        format!("{}\n", lines.join("\n")),
    )
    .unwrap();
    std::fs::write(tools.path().join("red"), "Cargo.toml\n").unwrap();
    let changed = [0, 1].map(|i| format!("crates/c{i}/src/lib.rs")).to_vec();
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", changed)],
        &at,
        run_dir.path(),
    );
    gate.tracks[0].clone()
}

#[test]
fn a_red_member_of_a_shared_run_is_named_by_its_own_package_not_the_runs_root() {
    let t = red_run(&[(
        "crates/c1/Cargo.toml",
        "crates/c1/src/lib.rs",
        "cannot find value `y`",
    )]);
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert_eq!(
        t.failed_checks,
        ["clippy (crates/c1/Cargo.toml): cannot find value `y` at crates/c1/src/lib.rs:1"],
        "{t:?}"
    );
}

/// Each red diagnostic of a shared run is named by the package cargo reported it in, not all of
/// them by the first one's.
#[test]
fn each_red_diagnostic_of_a_shared_run_is_named_by_its_own_package() {
    let t = red_run(&[
        (
            "crates/c1/Cargo.toml",
            "crates/c1/src/lib.rs",
            "cannot find value `y`",
        ),
        (
            "crates/c0/Cargo.toml",
            "crates/c0/src/lib.rs",
            "cannot find value `z`",
        ),
    ]);
    assert_eq!(
        t.failed_checks,
        [
            "clippy (crates/c1/Cargo.toml): cannot find value `y` at crates/c1/src/lib.rs:1",
            "clippy (crates/c0/Cargo.toml): cannot find value `z` at crates/c0/src/lib.rs:1",
        ],
        "{t:?}"
    );
}

/// A red diagnostic cargo gave no package of, or one outside the checkout, is named by the run's
/// own manifest.
#[test]
fn a_red_diagnostic_of_no_package_in_the_checkout_is_named_by_the_runs_manifest() {
    let t = red_run(&[
        ("", "crates/c1/src/lib.rs", "cannot find value `y`"),
        (
            "/elsewhere/dep/Cargo.toml",
            "src/lib.rs",
            "cannot find value `z`",
        ),
    ]);
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert_eq!(
        t.failed_checks,
        [
            "clippy (Cargo.toml): cannot find value `y` at crates/c1/src/lib.rs:1",
            "clippy (Cargo.toml): cannot find value `z` at src/lib.rs:1",
        ],
        "{t:?}"
    );
}

#[test]
fn a_changed_crate_its_workspace_excludes_keeps_its_own_run_beside_the_members_run() {
    let (repo, tools, run_dir) = (
        workspace(&[7]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path());
    members(tools.path(), repo.path(), "Cargo.toml", &crates(&[7]));
    let changed = [0, 6, 7]
        .map(|i| format!("crates/c{i}/src/lib.rs"))
        .to_vec();
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run(
        repo.path(),
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", changed)],
        &at,
        run_dir.path(),
    );
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    assert_eq!(
        clippy_runs_of(&calls(&log)),
        [
            format!("clippy --manifest-path Cargo.toml -p c0 -p c6{JSON}"),
            format!("clippy --manifest-path crates/c7/Cargo.toml{JSON}"),
        ]
    );
}
