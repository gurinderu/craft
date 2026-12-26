//! How the gate reads cargo's member list, and what it does without one: a banner a dev shell's
//! `shellHook` printed before the JSON, a list a Windows cargo wrote with `\`, and a red run that
//! stays red beside a package left unlinted (the bound on workspaces with no list:
//! `whole_rust_bound_tests.rs`).

use std::path::Path;
use std::time::Duration;

use super::tests::setup;
use super::whole_rust::meta::{object, relative, same, slashed, workspace_dir};
use super::whole_rust_tests::{cargo, clippy_runs, crates, files, members_as, workspace};
use super::{Gate, Status, run_whole};
use crate::state::Track;

const WORKSPACE: &str =
    "clippy --manifest-path Cargo.toml --workspace --all-targets --message-format=json";

/// The files of the workspace's crates `0..n`.
pub(super) fn first(n: usize) -> Vec<String> {
    (0..n)
        .flat_map(|i| {
            [
                format!("crates/c{i}/Cargo.toml"),
                format!("crates/c{i}/src/lib.rs"),
            ]
        })
        .collect()
}

/// The whole project's gate over the workspace's `files`, cargo set up by `also` with its tools'
/// directory and the checkout: the gate and its clippy runs.
pub(super) fn gated(files: Vec<String>, also: impl Fn(&Path, &Path)) -> (Gate, Vec<String>) {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path());
    also(tools.path(), repo.path());
    let at = setup(tools.path(), Duration::from_secs(30));
    let tracks = [Track::new("rust", files)];
    let (gate, _) = run_whole(repo.path(), (&tracks, true), &at, run_dir.path());
    (gate, clippy_runs(&log))
}

#[test]
fn a_banner_a_dev_shell_printed_before_the_member_list_is_read_past() {
    let as_is = |p: &Path| p.display().to_string();
    for pretty in [false, true] {
        let (gate, runs) = gated(files(), |tools, top| {
            members_as(tools, top, "Cargo.toml", &crates(&[]), (&as_is, pretty));
            std::fs::write(tools.join("banner"), "entering the dev shell {\nready\n").unwrap();
        });
        assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
        assert_eq!(runs, [WORKSPACE], "pretty: {pretty}");
    }
}

#[test]
fn a_member_list_cargo_wrote_with_backslashes_is_read_as_the_same_manifests() {
    let back = |p: &Path| p.display().to_string().replace('/', "\\");
    let (gate, runs) = gated(files(), |tools, top| {
        members_as(tools, top, "Cargo.toml", &crates(&[]), (&back, false));
    });
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert!(t.unanswered.is_empty(), "{t:?}");
    assert_eq!(runs, [WORKSPACE]);
}

#[test]
fn paths_are_compared_with_their_separators_made_one() {
    assert_eq!(slashed("crates/a\\Cargo.toml"), "crates/a/Cargo.toml");
    // git names a manifest with `/`, a path joined to it may add `\\`, and cargo on Windows `\\`.
    assert!(same("crates/a\\Cargo.toml", "crates\\a\\Cargo.toml"));
    assert!(!same("crates/a/Cargo.toml", "crates/b/Cargo.toml"));
    let windows_top = Path::new("\\w\\repo");
    assert_eq!(
        relative(windows_top, "/w/repo/crates/a/Cargo.toml").as_deref(),
        Some("crates/a/Cargo.toml")
    );
    let top = Path::new("/w/repo");
    let path = "\\w\\repo\\crates\\a\\Cargo.toml";
    assert_eq!(relative(top, path).as_deref(), Some("crates/a/Cargo.toml"));
    assert_eq!(relative(top, "/w/repository/Cargo.toml"), None);
    assert_eq!(relative(top, "/elsewhere/Cargo.toml"), None);
}

#[test]
fn the_member_list_is_the_last_json_object_or_what_follows_the_first_brace() {
    let one = "banner\n{\"a\": 1}\n";
    assert_eq!(object(one), Some(serde_json::json!({"a": 1})));
    let pretty = "banner\n{\n  \"a\": 2\n}\n";
    assert_eq!(object(pretty), Some(serde_json::json!({"a": 2})));
    let after = "banner\n{\"a\": 5}\nleft by the shell after it\n";
    assert_eq!(object(after), Some(serde_json::json!({"a": 5})));
    let braced = "a banner { of its own\n{\n  \"a\": 3\n}\n";
    assert_eq!(object(braced), Some(serde_json::json!({"a": 3})));
    // A line that opens the object and goes on: only its start reads it.
    let opened = "a banner { of its own\n{ \"a\": 6,\n  \"b\": 1 }\n";
    assert_eq!(object(opened), Some(serde_json::json!({"a": 6, "b": 1})));
    // The banner and the JSON on one line: only what follows the first `{` reads it.
    let inline = "dev shell ready {\"a\": 7}\n";
    assert_eq!(object(inline), Some(serde_json::json!({"a": 7})));
    assert_eq!(object("[1, 2]\n"), None);
    assert_eq!(object("no json at all\n"), None);
}

#[test]
fn a_red_run_stays_red_beside_a_package_another_run_left_unlinted() {
    let (gate, runs) = gated(first(2), |tools, top| {
        let manifest = top.canonicalize().unwrap().join("crates/c0/Cargo.toml");
        let red = serde_json::json!({"reason": "compiler-message", "manifest_path": manifest,
            "message": {"level": "error", "code": {"code": "E0425"}, "message": "cannot find value `y`",
                "spans": [{"is_primary": true, "file_name": "src/lib.rs", "line_start": 1}]}});
        std::fs::write(tools.join("red.json"), format!("{red}\n")).unwrap();
        std::fs::write(tools.join("red"), "crates_c0_Cargo.toml\n").unwrap();
        std::fs::write(tools.join("fail"), "crates_c1_Cargo.toml\n").unwrap();
    });
    assert_eq!(runs.len(), 2, "{runs:?}");
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Fail, "{t:?}");
    assert!(
        t.failed_checks
            .iter()
            .any(|c| c.starts_with("clippy (crates/c0/Cargo.toml): cannot find value")),
        "{t:?}"
    );
    assert!(
        t.unanswered.is_empty(),
        "a red track's verdict is its red: {t:?}"
    );
    assert_eq!(gate.exit().map(|e| e.verdict), Some("Block".to_owned()));
}

/// The cases as cargo 1.100 was seen to root them, by the names its rustc printed.
#[test]
fn a_packages_workspace_root_is_found_as_cargo_finds_it() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let package = "[package]\nname = \"p\"\n";
    for (at, text) in [
        (
            "",
            "[workspace]\nmembers = [\"both\"]\nexclude = [\"out\", \"both\"]\n",
        ),
        ("in/deep", package),
        ("out", package),
        ("both", package),
        ("own", "[workspace]\n[package]\nname = \"p\"\n"),
        ("own/sub", package),
        ("named", "[package]\nname = \"p\"\nworkspace = \"..\"\n"),
        ("named/sub", package),
        ("broken", "[package\n"),
        ("broken/sub", package),
    ] {
        std::fs::create_dir_all(d.join(at)).unwrap();
        std::fs::write(d.join(at).join("Cargo.toml"), text).unwrap();
    }
    for (of, root) in [
        ("in/deep", Some("")),
        // Excluded: its own root.
        ("out", Some("out")),
        // Listed and excluded: a member.
        ("both", Some("")),
        ("own", Some("own")),
        ("own/sub", Some("own")),
        ("named", None),
        ("named/sub", None),
        ("broken/sub", None),
    ] {
        assert_eq!(
            workspace_dir(&d.join(of).join("Cargo.toml")),
            root.map(|r| d.join(r)),
            "{of}"
        );
    }
}
