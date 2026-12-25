//! A `fresh` run its red gate ended: its restart marker keeps every name that run held — of a round
//! off `HEAD`'s history or on it —, through red gates in a row, for the first round whose lenses
//! read the branch; a finished round ends them (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::rebased::{Stop, chain_named, names_once, names_round_one, rewritten, stopped};
use common::restart::{finished, package, red, red_fresh};
use common::rounds::{link_of, round_one};
use serde_json::{Value, json};

/// Round 1, and only it, named by `done` and its report, none of it carried or judged.
fn names_only_round_one(done: &Value, text: &str, r1: &str) {
    let rr = &done["reReview"];
    assert_eq!((&done["ledger"], &rr["stillOpen"]), (&json!([]), &json!(0)));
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
    let (done, text) = finished(repo.path(), runs.path(), "r3", false, &[]);
    names_only_round_one(&done, &text, &r1);
    let (done, text) = finished(repo.path(), runs.path(), "r4", true, &[]);
    names_nothing(&done, &text);
}

#[test]
fn a_fresh_run_past_a_red_fresh_marker_names_what_it_kept() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = rewritten(repo.path(), runs.path());
    red_fresh(repo.path(), runs.path(), "r2", gate.path());
    let (done, text) = finished(repo.path(), runs.path(), "r3", true, &[]);
    names_only_round_one(&done, &text, &r1);
}

#[test]
fn two_red_fresh_runs_in_a_row_pass_the_names_on() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = rewritten(repo.path(), runs.path());
    red_fresh(repo.path(), runs.path(), "r2", gate.path());
    let marker = red_fresh(repo.path(), runs.path(), "r3", gate.path());
    assert_eq!(marker["notCarried"]["head"], json!(r1), "{marker}");
    let (done, text) = finished(repo.path(), runs.path(), "r4", false, &[]);
    names_only_round_one(&done, &text, &r1);
}

/// A red `fresh` run past a finished round still on the history: its marker keeps no rows of that
/// round, so it keeps its names, and the next run names them, judging none.
fn red_fresh_past_a_round_on_the_history(reds: &[&str], fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = round_one(repo.path(), runs.path());
    for name in reds {
        let marker = red_fresh(repo.path(), runs.path(), name, gate.path());
        assert_eq!(marker["notCarried"]["head"], json!(r1), "{marker}");
    }
    let (done, text) = finished(repo.path(), runs.path(), "last", fresh, &[]);
    names_only_round_one(&done, &text, &r1);
    assert_eq!(link_of(&runs.path().join("last"))["ledger"], json!([]));
}

#[test]
fn a_red_fresh_marker_past_a_round_on_the_history_keeps_its_names() {
    red_fresh_past_a_round_on_the_history(&["r2"], false);
    red_fresh_past_a_round_on_the_history(&["r2"], true);
}

#[test]
fn two_red_fresh_markers_past_a_round_on_the_history_pass_its_names_on() {
    red_fresh_past_a_round_on_the_history(&["r2", "r3"], false);
}

/// A rewrite, a killed run with a Medium of its own, then red `fresh` runs: the next run names the
/// Medium and round 1's findings, each once.
fn red_fresh_past_a_stopped_round(reds: &[&str], fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = rewritten(repo.path(), runs.path());
    stopped(repo.path(), runs.path(), "r2", false, true, Stop::Killed);
    let link = link_of(&runs.path().join("r2"));
    let r2 = link["head"].as_str().unwrap();
    for name in reds {
        red_fresh(repo.path(), runs.path(), name, gate.path());
    }
    let (done, text) = finished(repo.path(), runs.path(), "last", fresh, &[]);
    assert_eq!(
        chain_named(&done),
        [
            (json!(1), json!(r2), json!(1)),
            (json!(1), json!(r1), json!(3))
        ]
    );
    names_round_one(&done, &text, &r1);
    names_once(&text, &[(1, r2), (1, &r1)]);
    let own = "- **Medium** `src/lib.rs:1` — W: f overflows";
    assert_eq!(text.matches(own).count(), 1, "{text}");
}

#[test]
fn a_run_past_a_red_fresh_marker_names_a_stopped_rounds_findings_and_the_ones_it_kept() {
    red_fresh_past_a_stopped_round(&["r3"], false);
}

#[test]
fn a_fresh_run_past_a_red_fresh_marker_names_a_stopped_rounds_findings_and_the_ones_it_kept() {
    red_fresh_past_a_stopped_round(&["r3"], true);
}

#[test]
fn two_red_fresh_runs_pass_on_a_stopped_rounds_findings_and_the_ones_it_kept() {
    red_fresh_past_a_stopped_round(&["r3", "r4"], false);
}
