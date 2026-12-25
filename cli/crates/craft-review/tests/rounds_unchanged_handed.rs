//! A gate handed on to a run (`--gate-from`) is read before the last round's verdict is kept: a red
//! one ends the run as it does a `fresh` one, and one that cannot be used or established nothing
//! makes it read the whole diff (realm @nick/craft, node #1054).
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};

use common::approved::Approved;
use common::rounds::{commit, ended_at_once, read_again};
use craft_review::gate::{GateSetup, alone};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// What the reason says of a red run beside the round.
const RED: &str = "was ended by a red gate";

/// A gate whose tools are looked up in `tools` alone.
fn gate(tools: &Path) -> GateSetup {
    GateSetup {
        path: Some(tools.into()),
        ..GateSetup::default()
    }
}

/// A directory holding a `cargo` that finds nothing wrong.
fn green() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    common::exe::write_executable(&dir.path().join("cargo"), "#!/bin/sh\n").unwrap();
    dir
}

/// A branch approved by a round with a green gate of its own, and that gate's tools.
fn gated() -> (Approved, tempfile::TempDir) {
    let tools = green();
    let b = Approved::by(|o| o.gate = Some(gate(tools.path())));
    (b, tools)
}

/// The directory `craft review gate` leaves over `base` with `tools`, kept away from the runs, its
/// outcome `want`.
fn alone_in(b: &Approved, base: Option<&str>, tools: &Path, want: &str) -> PathBuf {
    let dir = b.gate.path().join(format!("alone-{want}"));
    let out = alone::alone(b.repo.path(), base, &dir, &gate(tools)).unwrap();
    assert_eq!(out["outcome"], json!(want), "{out}");
    dir
}

/// The run `name` handed the gate in `from`.
fn handed(b: &Approved, name: &str, from: PathBuf) -> StartOptions {
    StartOptions {
        gate_from: Some(from),
        ..b.at(name)
    }
}

/// The run `asked` ends at its red gate before any lens.
#[track_caller]
fn blocked(asked: &StartOptions) {
    let done = step::start(asked).unwrap();
    ended_at_once(&done);
    assert_eq!(done["verdict"], json!("Block"), "{done}");
    let line = done["line"].as_str().unwrap();
    assert!(line.contains("mechanical gate is red"), "{line}");
    let state = std::fs::read_to_string(asked.run_dir.join("state.json")).unwrap();
    let state: Value = serde_json::from_str(&state).unwrap();
    let why = state["chain"]["rescan"].as_str().unwrap();
    assert!(
        why.contains("the gate handed to this run (`--gate-from`) is red"),
        "{why}"
    );
}

#[test]
fn a_red_gate_handed_on_blocks_and_ends_the_verdict_before_it() {
    let (b, _tools) = gated();
    let red = alone_in(&b, None, b.gate.path(), "fail");
    blocked(&handed(&b, "r2", red));
    b.reads_once(&b.at("r3"), RED);
}

/// A delta that would be widened to the whole branch keeps to the range its gate judged, or the
/// red answer would be refused as another change's.
#[test]
fn a_red_gate_handed_to_a_delta_blocks_it_too() {
    let (b, _tools) = gated();
    commit(b.repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    common::rounds::clean_round(&b.at("r2"));
    let red = alone_in(&b, Some(&b.head), b.gate.path(), "fail");
    blocked(&StartOptions {
        base: Some(b.head.clone()),
        delta: true,
        ..handed(&b, "r3", red)
    });
}

/// Nor does a rebase alone, over which nothing is read, pass a red gate by.
#[test]
fn a_red_gate_handed_to_a_run_with_nothing_but_a_rebase_blocks_it_too() {
    let (b, _tools) = gated();
    common::moved::rebased_over(b.repo.path(), "src/other.rs", "pub fn g() -> u8 { 0 }\n");
    let red = alone_in(&b, None, b.gate.path(), "fail");
    blocked(&handed(&b, "r2", red));
}

#[test]
fn a_green_gate_handed_on_keeps_the_verdict() {
    let (b, tools) = gated();
    let from = alone_in(&b, None, tools.path(), "pass");
    let done = step::start(&handed(&b, "r2", from)).unwrap();
    ended_at_once(&done);
    let kept = &done["reReview"]["unchanged"]["verdict"];
    assert_eq!(kept, &json!("Approve"), "{done}");
}

/// Of a gate that says nothing of this change the run knows no more than without one.
#[test]
fn a_gate_handed_on_that_answers_nothing_reads_it_all_again() {
    const WHY: &str = "the gate handed to this run (`--gate-from`) established nothing";
    let (b, tools) = gated();
    let bare = tempfile::tempdir().unwrap();
    let unknown = alone_in(&b, None, bare.path(), "unknown");
    read_again(&handed(&b, "unknown", unknown), WHY);

    let (b, _tools) = gated();
    // Why it says nothing is said.
    let unread = format!("{WHY}: the launching run's gate in `");
    let from = b.gate.path().join("no-such");
    read_again(&handed(&b, "none", from), &unread);

    // Another change's, red or green, is none of this one's.
    let (b, _tools) = gated();
    commit(b.repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let other = alone_in(&b, None, tools.path(), "pass");
    common::git(b.repo.path(), &["reset", "-q", "--hard", &b.head]);
    read_again(&handed(&b, "other", other), WHY);
}
