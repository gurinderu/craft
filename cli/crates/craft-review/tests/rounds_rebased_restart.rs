//! A `fresh` run its red gate ended on a rewritten branch: its restart marker keeps the names that
//! run held of a round off `HEAD`'s history, through red gates in a row, for the first round whose
//! lenses read the branch; a finished round ends them, and a marker past a round on the history
//! keeps none — that run's rows were its own to set aside (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::git;
use common::rebased::{chain_named, names_once, names_round_one, rewritten};
use common::rounds::{at, drive, link_of, report, round_one};
use craft_review::gate::GateSetup;
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The rounds fixture with a Cargo package at its top, in the trunk, so the gate has one to lint.
fn package() -> tempfile::TempDir {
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
fn red() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let error = json!({"reason": "compiler-message", "message": {"level": "error", "code": {"code": "E0308"},
        "message": "mismatched types", "spans": [{"file_name": "src/lib.rs", "line_start": 1, "is_primary": true}]}});
    let script =
        format!("#!/bin/sh\ncase \"$*\" in *pedantic*) : ;; *) printf '%s\\n' '{error}' ;; esac\n");
    common::exe::write_executable(&dir.path().join("cargo"), &script).unwrap();
    dir
}

/// The `fresh` run `name`, ended by the red gate in `tools` before any lens: its restart marker.
fn red_fresh(repo: &Path, runs: &Path, name: &str, tools: &Path) -> Value {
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

/// The finished run `name`, `fresh` or not, with no gate: its step and its report.
fn finished(repo: &Path, runs: &Path, name: &str, fresh: bool) -> (Value, String) {
    let s = step::start(&StartOptions {
        fresh,
        ..at(repo, runs, name)
    })
    .unwrap();
    let done = drive(&runs.join(name), s, &[]);
    let text = report(&done);
    (done, text)
}

/// Round 1, and only it, named by `done` and its report, none of it carried.
fn names_only_round_one(done: &Value, text: &str, r1: &str) {
    assert_eq!(chain_named(done), [(json!(1), json!(r1), json!(3))]);
    names_round_one(done, text, r1);
    names_once(text, &[(1, r1)]);
}

/// A step and its report that name no round they did not judge.
fn names_nothing(done: &Value, text: &str) {
    assert!(chain_named(done).is_empty(), "{}", done["reReview"]);
    assert!(!text.contains("Not carried"), "{text}");
}

/// Red `fresh`, then a plain run: it names round 1 from the marker; the `fresh` run after that
/// finished round names nothing.
#[test]
fn a_run_past_a_red_fresh_marker_names_what_it_kept_and_the_names_end_there() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = rewritten(repo.path(), runs.path());
    let marker = red_fresh(repo.path(), runs.path(), "r2", gate.path());
    assert_eq!(marker["notCarried"]["head"], json!(r1), "{marker}");
    let (done, text) = finished(repo.path(), runs.path(), "r3", false);
    names_only_round_one(&done, &text, &r1);
    let (done, text) = finished(repo.path(), runs.path(), "r4", true);
    names_nothing(&done, &text);
}

#[test]
fn a_fresh_run_past_a_red_fresh_marker_names_what_it_kept() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = rewritten(repo.path(), runs.path());
    red_fresh(repo.path(), runs.path(), "r2", gate.path());
    let (done, text) = finished(repo.path(), runs.path(), "r3", true);
    names_only_round_one(&done, &text, &r1);
}

#[test]
fn two_red_fresh_runs_in_a_row_pass_the_names_on() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = rewritten(repo.path(), runs.path());
    red_fresh(repo.path(), runs.path(), "r2", gate.path());
    let marker = red_fresh(repo.path(), runs.path(), "r3", gate.path());
    assert_eq!(marker["notCarried"]["head"], json!(r1), "{marker}");
    let (done, text) = finished(repo.path(), runs.path(), "r4", false);
    names_only_round_one(&done, &text, &r1);
}

/// A red `fresh` run past a round still on the history set that round's rows aside itself: its
/// marker keeps no names, and the next run names nothing.
#[test]
fn a_red_fresh_marker_past_a_round_on_the_history_keeps_no_names() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    round_one(repo.path(), runs.path());
    let marker = red_fresh(repo.path(), runs.path(), "r2", gate.path());
    assert!(marker.get("notCarried").is_none(), "{marker}");
    let (done, text) = finished(repo.path(), runs.path(), "r3", false);
    names_nothing(&done, &text);
}
