//! A `fresh` run its red gate ended before any lens, which files a restart marker, and the runs
//! after it (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;

use super::rounds::{adjudicators, at, drive, link_of, report};
use super::{git, ids};
use craft_review::gate::GateSetup;
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The rounds fixture with a Cargo package at its top, in the trunk, so the gate has one to lint.
pub fn package() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    let manifest = "[package]\nname = \"f\"\nversion = \"0.1.0\"\n";
    std::fs::write(d.join("Cargo.toml"), manifest).unwrap();
    std::fs::write(d.join("src/lib.rs"), "").unwrap();
    std::fs::write(d.join("src/other.rs"), "pub fn g() {}\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(d, &["commit", "-qam", "feat: add f, which never fails"]);
    dir
}

/// A directory holding a `cargo` whose clippy prints a compile error: a red gate.
pub fn red() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let error = json!({"reason": "compiler-message", "message": {"level": "error", "code": {"code": "E0308"},
        "message": "mismatched types", "spans": [{"file_name": "src/lib.rs", "line_start": 1, "is_primary": true}]}});
    let script =
        format!("#!/bin/sh\ncase \"$*\" in *pedantic*) : ;; *) printf '%s\\n' '{error}' ;; esac\n");
    super::exe::write_executable(&dir.path().join("cargo"), &script).unwrap();
    dir
}

/// The `fresh` run `name`, ended by the red gate in `tools` before any lens: its restart marker.
pub fn red_fresh(repo: &Path, runs: &Path, name: &str, tools: &Path) -> Value {
    let gate = GateSetup {
        path: Some(tools.as_os_str().to_owned()),
        ..GateSetup::default()
    };
    let done = step::start(&StartOptions {
        fresh: true,
        gate: Some(gate),
        ..at(repo, runs, name)
    })
    .unwrap();
    assert_eq!(done["verdict"], json!("Block"), "{done}");
    let link = link_of(&runs.join(name));
    assert_eq!(
        (&link["restart"], &link["ledger"]),
        (&json!(true), &json!([]))
    );
    link
}

/// The plain run `asked`, asking what no round covered, ended by the red gate in `tools`: it files
/// nothing for the branch's next round.
pub fn red_plain(asked: StartOptions, tools: &Path) {
    let gate = GateSetup {
        path: Some(tools.as_os_str().to_owned()),
        ..GateSetup::default()
    };
    let run = asked.run_dir.clone();
    let done = step::start(&StartOptions {
        strict: true,
        gate: Some(gate),
        ..asked
    })
    .unwrap();
    assert_eq!(done["verdict"], json!("Block"), "{done}");
    assert_eq!(done["reReview"]["unchanged"], json!(null), "{done}");
    assert!(!run.join("round.json").exists());
}

/// The finished run `name`, `fresh` or not, with no gate, its errors lens reporting `first`: its
/// step and its report. It judges no prior finding, nor does one that hands out no task: a repeat of
/// a finished round.
pub fn finished(
    repo: &Path,
    runs: &Path,
    name: &str,
    fresh: bool,
    first: &[Value],
) -> (Value, String) {
    let s = step::start(&StartOptions {
        fresh,
        ..at(repo, runs, name)
    })
    .unwrap();
    if s["done"] == json!(false) {
        assert_eq!(adjudicators(&s), 0, "{:?}", ids(&s));
    }
    let done = drive(&runs.join(name), s, first);
    let text = report(&done);
    (done, text)
}
