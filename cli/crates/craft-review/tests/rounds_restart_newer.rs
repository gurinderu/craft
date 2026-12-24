//! A restart marker on `HEAD`'s history beside a round a rewrite left off it: the next run, `fresh`
//! or not, names that round when it was filed since the marker's run started, and after it what the
//! marker kept; else what the marker kept alone. A plain run's reason says which. Each round is
//! named once a report, with what its own record holds open now, whoever named or judged it before
//! (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rebased::{Stop, chain_named, names_once, rewrite, rewritten, stopped};
use common::restart::{finished, package, red, red_fresh};
use common::rounds::{at, commit, drive, found, judged, link_of, report, round_one};
use common::{assert_contains_all, git};
use craft_review::rereview::interrupted::file_saved;
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The reason of a run asked for `fresh`.
const FRESH: &str = "fresh: a new chain was asked for";

/// The reason of a plain run past a round off the history.
const OFF: &str = "an earlier round whose head is not on HEAD's history";

/// The High the round after the marker finds, and the line naming it.
fn high() -> [Value; 1] {
    [found("High", "RS-V", "V: f truncates")]
}
const HIGH: &str = "- **High** `src/lib.rs:1` — V: f truncates";

/// Whether the reason of `done` is `plain`'s, or `fresh`'s own.
fn reason_is(done: &Value, fresh: bool, plain: &str) {
    let reason = done["reReview"]["reason"].as_str().unwrap();
    assert!(
        reason.contains(if fresh { FRESH } else { plain }),
        "{reason}"
    );
}

/// Round 1 — `rebased` off the history or left on it —, a red `fresh` run, a fix commit, a finished
/// round with a High, and that commit amended: the next run names the High, then round 1, which
/// the marker kept.
fn past_a_newer_round(rebased: bool, fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let r1 = if rebased {
        rewritten(repo.path(), runs.path())
    } else {
        round_one(repo.path(), runs.path())
    };
    red_fresh(repo.path(), runs.path(), "r2", gate.path());
    let r3 = commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let (done, _) = finished(repo.path(), runs.path(), "r3", false, &high());
    assert_eq!(chain_named(&done), [(json!(1), json!(r1), json!(3))]);
    rewrite(repo.path(), "fix, reworded");
    let (done, text) = finished(repo.path(), runs.path(), "r4", fresh, &[]);
    names(&done, &text, &[(1, &r3, 1), (1, &r1, 3)]);
    assert_contains_all(&text, &[HIGH]);
    reason_is(&done, fresh, OFF);
}

#[test]
fn a_run_past_a_marker_names_a_newer_round_a_rewrite_left() {
    past_a_newer_round(true, false);
}

#[test]
fn a_fresh_run_past_a_marker_names_a_newer_round_a_rewrite_left() {
    past_a_newer_round(true, true);
}

#[test]
fn a_run_past_a_marker_and_an_older_round_on_the_history_names_the_newer_one_off_it() {
    past_a_newer_round(false, false);
}

#[test]
fn a_fresh_run_past_a_marker_and_an_older_round_on_the_history_names_the_newer_one_off_it() {
    past_a_newer_round(false, true);
}

/// A round still running on the old head while the branch is rewritten and a red `fresh` run files
/// its marker: finished after it, it is the round the next run names.
fn past_a_round_filed_after_the_marker(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let slow = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    rewrite(repo.path(), "feat: add f, reworded");
    let marker = red_fresh(repo.path(), runs.path(), "r2", gate.path());
    assert!(marker.get("notCarried").is_none(), "{marker}");
    let done = drive(&runs.path().join("r1"), slow, &high());
    let r1 = done["head"].as_str().unwrap().to_owned();
    let (done, text) = finished(repo.path(), runs.path(), "r3", fresh, &[]);
    assert_eq!(chain_named(&done), [(json!(1), json!(r1), json!(1))]);
    names_once(&text, &[(1, &r1)]);
    assert_contains_all(&text, &[HIGH]);
    reason_is(&done, fresh, OFF);
}

#[test]
fn a_run_names_a_round_off_the_history_that_finished_after_the_marker() {
    past_a_round_filed_after_the_marker(false);
    past_a_round_filed_after_the_marker(true);
}

/// Round 1 off the history, a finished round with a High on it, then a red `fresh` run: the marker
/// is the newest, so what it kept is named, never the older round 1.
fn past_an_older_round(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    rewritten(repo.path(), runs.path());
    let (done, _) = finished(repo.path(), runs.path(), "r2", false, &high());
    let r2 = done["head"].as_str().unwrap().to_owned();
    assert!(link_of(&runs.path().join("r2")).get("notCarried").is_none());
    red_fresh(repo.path(), runs.path(), "r3", gate.path());
    git(
        repo.path(),
        &["commit", "-q", "--allow-empty", "-m", "next"],
    );
    let (done, text) = finished(repo.path(), runs.path(), "r4", fresh, &[]);
    assert_eq!(chain_named(&done), [(json!(1), json!(r2), json!(1))]);
    names_once(&text, &[(1, &r2)]);
    assert_contains_all(&text, &[HIGH]);
    reason_is(
        &done,
        fresh,
        "started a new chain (fresh) and its gate was red",
    );
}

#[test]
fn a_marker_newer_than_the_round_a_rewrite_left_names_what_it_kept() {
    past_an_older_round(false);
    past_an_older_round(true);
}

/// The rounds `done` names, each once in its report: a round, its head and its count
/// of open findings, outermost first.
fn names(done: &Value, text: &str, rounds: &[(u32, &str, u32)]) {
    let want: Vec<_> = rounds
        .iter()
        .map(|(n, head, open)| (json!(n), json!(head), json!(open)))
        .collect();
    assert_eq!(chain_named(done), want, "{}", done["reReview"]);
    let once: Vec<_> = rounds.iter().map(|(n, head, _)| (*n, *head)).collect();
    names_once(text, &once);
}

/// Round 1 stopped before any lens answered, a rewrite, a finished round with a High, a red `fresh`
/// run whose marker keeps it, and round 1 resumed to its end with `own`: the next run names `own`'s
/// round, when it has any, and the High.
fn past_a_resumed_round(own: &[Value], fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let slow = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    assert_eq!(file_saved(&runs.path().join("r1")), None);
    rewrite(repo.path(), "feat: add f, reworded");
    let (done, _) = finished(repo.path(), runs.path(), "r2", false, &high());
    let r2 = done["head"].as_str().unwrap().to_owned();
    let marker = red_fresh(repo.path(), runs.path(), "r3", gate.path());
    assert_eq!(marker["notCarried"]["head"], json!(r2), "{marker}");
    let done = drive(&runs.path().join("r1"), slow, own);
    let r1 = done["head"].as_str().unwrap().to_owned();
    let (done, text) = finished(repo.path(), runs.path(), "r4", fresh, &[]);
    if own.is_empty() {
        names(&done, &text, &[(1, &r2, 1)]);
    } else {
        names(&done, &text, &[(1, &r1, 1), (1, &r2, 1)]);
        assert_contains_all(&text, &["- **High** `src/lib.rs:1` — S: f is slow"]);
    }
    assert_eq!(text.matches(HIGH).count(), 1, "{text}");
    assert_eq!(link_of(&runs.path().join("r4"))["ledger"], json!([]));
    reason_is(&done, fresh, OFF);
}

#[test]
fn a_run_past_a_marker_and_a_clean_round_resumed_after_it_names_what_the_marker_kept() {
    past_a_resumed_round(&[], false);
    past_a_resumed_round(&[], true);
}

#[test]
fn a_run_past_a_marker_and_a_resumed_round_with_findings_names_both() {
    let own = [found("High", "RS-S", "S: f is slow")];
    past_a_resumed_round(&own, false);
    past_a_resumed_round(&own, true);
}

/// A clean round, a fix commit whose round leaves a High, a red `fresh` run there, that commit
/// amended and reviewed on the clean round, then the amend undone: the High is named.
fn past_an_undone_amend(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    finished(repo.path(), runs.path(), "r1", false, &[]);
    let kept = commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    finished(repo.path(), runs.path(), "r2", false, &high());
    red_fresh(repo.path(), runs.path(), "r3", gate.path());
    rewrite(repo.path(), "fix, reworded");
    let (done, _) = finished(repo.path(), runs.path(), "r4", false, &[]);
    assert_eq!(done["reReview"]["chained"], json!(true));
    git(repo.path(), &["reset", "-q", "--hard", &kept]);
    let (done, text) = finished(repo.path(), runs.path(), "r5", fresh, &[]);
    names(&done, &text, &[(2, &kept, 1)]);
    assert_contains_all(&text, &[HIGH]);
}

#[test]
fn a_run_past_a_marker_and_an_undone_amend_names_what_the_marker_kept() {
    past_an_undone_amend(false);
    past_an_undone_amend(true);
}

/// Round 1 stopped with a Medium of its own, a rewrite, a finished round with a High, a red
/// `fresh` run, and round 1's INCOMPLETE link filed again: the next run names both.
fn past_a_link_filed_again(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    stopped(repo, runs, "r1", false, true, Stop::Killed);
    let r1 = link_of(&runs.join("r1"))["head"].clone();
    rewrite(repo, "feat: add f, reworded");
    let (done, _) = finished(repo, runs, "r2", false, &high());
    let r2 = done["head"].as_str().unwrap().to_owned();
    red_fresh(repo, runs, "r3", gate.path());
    assert_eq!(file_saved(&runs.join("r1")), None);
    let (done, text) = finished(repo, runs, "r4", fresh, &[]);
    names(&done, &text, &[(1, r1.as_str().unwrap(), 1), (1, &r2, 1)]);
    assert_contains_all(&text, &[HIGH, "W: f overflows"]);
}

#[test]
fn a_run_past_a_marker_and_an_incomplete_link_filed_again_names_both() {
    past_a_link_filed_again(false);
    past_a_link_filed_again(true);
}

/// The marker kept the very round whose link is filed again after it: that round is named once.
fn past_the_round_the_marker_kept(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    stopped(repo, runs, "r1", false, true, Stop::Killed);
    let r1 = link_of(&runs.join("r1"))["head"].clone();
    rewrite(repo, "feat: add f, reworded");
    let marker = red_fresh(repo, runs, "r2", gate.path());
    assert_eq!(marker["notCarried"]["head"], r1, "{marker}");
    assert_eq!(file_saved(&runs.join("r1")), None);
    let (done, text) = finished(repo, runs, "r3", fresh, &[]);
    names(&done, &text, &[(1, r1.as_str().unwrap(), 1)]);
}

#[test]
fn a_round_the_marker_kept_and_filed_again_after_it_is_named_once() {
    past_the_round_the_marker_kept(false);
    past_the_round_the_marker_kept(true);
}

/// Two finished rounds past the marker, the first naming what it kept, then the branch reset to the
/// marker's head: the next run names the second round's High and, once more, what the marker kept.
fn past_rounds_that_named_it(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let r1 = rewritten(repo, runs);
    let marker = red_fresh(repo, runs, "r2", gate.path());
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let (done, text) = finished(repo, runs, "r3", false, &[]);
    names(&done, &text, &[(1, &r1, 3)]);
    let r4 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 3 }\n");
    let (done, _) = finished(repo, runs, "r4", false, &high());
    assert_eq!(done["reReview"]["chained"], json!(true));
    let head = marker["head"].as_str().unwrap();
    git(repo, &["reset", "-q", "--hard", head]);
    let (done, text) = finished(repo, runs, "r5", fresh, &[]);
    names(&done, &text, &[(2, &r4, 1), (1, &r1, 3)]);
}

#[test]
fn what_a_marker_kept_is_named_again_past_a_chain_that_named_it() {
    past_rounds_that_named_it(false);
    past_rounds_that_named_it(true);
}

/// A run past the marker stopped, with a Medium of its own or not, then a rewrite: its own round,
/// when it has findings, and what the marker kept, each once.
fn past_a_stopped_run_that_saw_the_marker(own: bool, fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let r1 = rewritten(repo, runs);
    red_fresh(repo, runs, "r2", gate.path());
    let r3 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    stopped(repo, runs, "r3", false, own, Stop::Killed);
    rewrite(repo, "fix, reworded");
    let (done, text) = finished(repo, runs, "r4", fresh, &[]);
    let both = [(1, r3.as_str(), 1), (1, r1.as_str(), 3)];
    names(&done, &text, if own { &both } else { &both[1..] });
}

#[test]
fn a_stopped_run_that_saw_the_marker_leaves_each_round_named_once() {
    for own in [true, false] {
        past_a_stopped_run_that_saw_the_marker(own, false);
        past_a_stopped_run_that_saw_the_marker(own, true);
    }
}

/// Starts the `fresh` delta `name` from `base`, a round's head: it joins that round's chain.
fn join(repo: &Path, runs: &Path, name: &str, base: &str) -> Value {
    step::start(&StartOptions {
        fresh: true,
        delta: true,
        base: Some(base.to_owned()),
        ..at(repo, runs, name)
    })
    .unwrap()
}

/// That run finished, its adjudicators clearing what it judges or not.
fn joined(repo: &Path, runs: &Path, name: &str, base: &str, cleared: bool) -> (Value, String) {
    let s = join(repo, runs, name, base);
    let done = judged(&runs.join(name), s, &[], cleared);
    assert_eq!(done["reReview"]["joined"], json!(true));
    let text = report(&done);
    (done, text)
}

/// A `fresh` delta past the marker continues an older round's chain and names what the marker
/// kept, which it does not judge; the run after it names it no more, or, when that delta is
/// amended away, names it again.
fn past_a_delta_that_stepped_over_the_marker(amended: bool, fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let (done, _) = finished(repo, runs, "r1", false, &[]);
    let base = done["head"].as_str().unwrap().to_owned();
    red_fresh(repo, runs, "r2", gate.path());
    let r3 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    finished(repo, runs, "r3", false, &high());
    rewrite(repo, "fix, reworded");
    let marker = red_fresh(repo, runs, "r4", gate.path());
    assert_eq!(marker["notCarried"]["head"], json!(r3), "{marker}");
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 3 }\n");
    let (done, text) = joined(repo, runs, "r5", &base, false);
    names(&done, &text, &[(1, &r3, 1)]);
    assert_contains_all(&text, &[HIGH, "this run continues does not carry them"]);
    if amended {
        rewrite(repo, "second fix, reworded");
    }
    let (done, text) = finished(repo, runs, "r6", fresh, &[]);
    let kept = [(1, r3.as_str(), 1)];
    names(&done, &text, if amended { &kept } else { &[] });
}

#[test]
fn a_fresh_delta_past_the_marker_names_what_it_kept() {
    for fresh in [false, true] {
        past_a_delta_that_stepped_over_the_marker(false, fresh);
        past_a_delta_that_stepped_over_the_marker(true, fresh);
    }
}

/// A round still running on an old head finishes after the marker: a `fresh` delta that joins an
/// older round past that marker names it too.
#[test]
fn a_fresh_delta_past_the_marker_names_a_round_off_the_history_filed_after_it() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let (done, _) = finished(repo, runs, "r1", false, &[]);
    let base = done["head"].as_str().unwrap().to_owned();
    let r2 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let slow = step::start(&at(repo, runs, "r2")).unwrap();
    rewrite(repo, "fix, reworded");
    red_fresh(repo, runs, "r3", gate.path());
    drive(&runs.join("r2"), slow, &high());
    let (done, text) = joined(repo, runs, "r4", &base, false);
    names(&done, &text, &[(2, &r2, 1)]);
}

/// A `fresh` delta past the marker that stops keeps what the marker kept in its link: the run
/// building on it names it.
#[test]
fn a_fresh_delta_past_the_marker_that_stops_leaves_what_it_kept_to_the_next_run() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let (done, _) = finished(repo, runs, "r1", false, &[]);
    let base = done["head"].as_str().unwrap().to_owned();
    red_fresh(repo, runs, "r2", gate.path());
    let r3 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    finished(repo, runs, "r3", false, &high());
    rewrite(repo, "fix, reworded");
    red_fresh(repo, runs, "r4", gate.path());
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 3 }\n");
    join(repo, runs, "r5", &base);
    assert_eq!(file_saved(&runs.join("r5")), None);
    let (done, text) = finished(repo, runs, "r6", false, &[]);
    let r5 = runs.join("r5").display().to_string();
    assert_eq!(done["reReview"]["priorRun"], json!(r5));
    names(&done, &text, &[(1, &r3, 1)]);
}

/// The marker kept a stopped round and what that one kept: a `fresh` delta joining the stopped
/// round judges it, and names the other once, though both the round and the marker kept it.
#[test]
fn a_fresh_delta_past_the_marker_names_no_round_it_judges_and_the_others_once() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let r1 = rewritten(repo, runs);
    let r2 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    stopped(repo, runs, "r2", false, true, Stop::Killed);
    let marker = red_fresh(repo, runs, "r3", gate.path());
    assert_eq!(marker["notCarried"]["head"], json!(r2), "{marker}");
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 3 }\n");
    let (done, text) = joined(repo, runs, "r4", &r2, false);
    names(&done, &text, &[(1, &r1, 3)]);
}

/// Two rounds still running on two old heads while a red `fresh` run files its marker: finished
/// after it, neither having seen the other, both are named, the later started first.
fn past_two_late_rounds(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let first = step::start(&at(repo, runs, "r1")).unwrap();
    rewrite(repo, "feat: add f, reworded");
    let second = step::start(&at(repo, runs, "r2")).unwrap();
    rewrite(repo, "feat: add f, reworded again");
    red_fresh(repo, runs, "r3", gate.path());
    let own = [found("High", "RS-S", "S: f is slow")];
    let r1 = drive(&runs.join("r1"), first, &own)["head"].clone();
    let r2 = drive(&runs.join("r2"), second, &high())["head"].clone();
    let (done, text) = finished(repo, runs, "r4", fresh, &[]);
    let (r1, r2) = (r1.as_str().unwrap(), r2.as_str().unwrap());
    names(&done, &text, &[(1, r2, 1), (1, r1, 1)]);
    assert_contains_all(&text, &[HIGH, "- **High** `src/lib.rs:1` — S: f is slow"]);
}

#[test]
fn a_run_past_a_marker_names_every_round_off_the_history_filed_after_it() {
    past_two_late_rounds(false);
    past_two_late_rounds(true);
}

/// A round built on a stopped one, both off the history and filed again after the marker, the
/// stopped one resumed to a finding the other never saw: both are named.
fn past_a_resumed_round_and_the_one_built_on_it(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let slow = step::start(&at(repo, runs, "r1")).unwrap();
    assert_eq!(file_saved(&runs.join("r1")), None);
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    stopped(repo, runs, "r2", false, true, Stop::Killed);
    let r2 = link_of(&runs.join("r2"))["head"].clone();
    git(repo, &["reset", "-q", "--soft", "HEAD~1"]);
    rewrite(repo, "feat: add f, reworded");
    red_fresh(repo, runs, "r3", gate.path());
    let r1 = drive(&runs.join("r1"), slow, &high())["head"].clone();
    assert_eq!(file_saved(&runs.join("r2")), None);
    let (done, text) = finished(repo, runs, "r4", fresh, &[]);
    let (r1, r2) = (r1.as_str().unwrap(), r2.as_str().unwrap());
    names(&done, &text, &[(2, r2, 1), (1, r1, 1)]);
    assert_contains_all(&text, &[HIGH, "W: f overflows"]);
}

#[test]
fn a_round_resumed_after_another_was_built_on_it_is_named_beside_that_one() {
    past_a_resumed_round_and_the_one_built_on_it(false);
    past_a_resumed_round_and_the_one_built_on_it(true);
}

/// Two rounds past the marker, the second judging the first's High again, then the branch reset
/// before them: each is named as its own record has it.
fn past_a_round_built_on_another(fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let marker = red_fresh(repo, runs, "r1", gate.path());
    let r2 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    finished(repo, runs, "r2", false, &high());
    let r3 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 3 }\n");
    let s = step::start(&at(repo, runs, "r3")).unwrap();
    drive(&runs.join("r3"), s, &[]);
    let head = marker["head"].as_str().unwrap();
    git(repo, &["reset", "-q", "--hard", head]);
    let (done, text) = finished(repo, runs, "r4", fresh, &[]);
    names(&done, &text, &[(2, &r3, 1), (1, &r2, 1)]);
}

#[test]
fn a_round_a_later_one_was_built_on_is_named_beside_it() {
    past_a_round_built_on_another(false);
    past_a_round_built_on_another(true);
}

/// A `fresh` delta past the marker continues the very round the marker kept, judging its High
/// again, and leaves the history: that round is named as its own record has it, after the delta's
/// when it left the High open.
fn past_a_delta_that_judged_what_the_marker_kept(cleared: bool, fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let (done, _) = finished(repo, runs, "r1", false, &high());
    let r1 = done["head"].as_str().unwrap().to_owned();
    let marker = red_fresh(repo, runs, "r2", gate.path());
    assert_eq!(marker["notCarried"]["head"], json!(r1), "{marker}");
    let r3 = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let (done, text) = joined(repo, runs, "r3", &r1, cleared);
    names(&done, &text, &[]);
    git(repo, &["reset", "-q", "--hard", &r1]);
    let (done, text) = finished(repo, runs, "r4", fresh, &[]);
    let both = [(2, r3.as_str(), 1), (1, r1.as_str(), 1)];
    names(&done, &text, if cleared { &both[1..] } else { &both });
    assert_contains_all(&text, &[HIGH]);
}

#[test]
fn what_a_marker_kept_is_named_past_a_round_that_judged_it_on_code_the_branch_lost() {
    for fresh in [false, true] {
        past_a_delta_that_judged_what_the_marker_kept(true, fresh);
        past_a_delta_that_judged_what_the_marker_kept(false, fresh);
    }
}

/// Round 1 stopped with a Medium no verifier judged, then kept by a red `fresh` run's marker, or,
/// past a rewrite, by a stopped run's link; round 1 resumed to its end, the Medium refuted or
/// confirmed: the next run names what round 1 holds open now.
fn past_a_kept_round_resumed(marker: bool, cleared: bool, fresh: bool) {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    stopped(repo, runs, "r1", false, true, Stop::Killed);
    let r1 = link_of(&runs.join("r1"))["head"].clone();
    if marker {
        red_fresh(repo, runs, "r2", gate.path());
    } else {
        rewrite(repo, "feat: add f, reworded");
        stopped(repo, runs, "r2", false, false, Stop::Killed);
    }
    let link = link_of(&runs.join("r2"));
    assert_eq!(link["notCarried"]["head"], r1, "{link}");
    let s = step::submit(&runs.join("r1"), None).unwrap();
    judged(&runs.join("r1"), s, &[], cleared);
    let (done, text) = finished(repo, runs, "r3", fresh, &[]);
    let own = [(1, r1.as_str().unwrap(), 1)];
    names(&done, &text, if cleared { &[] } else { &own });
}

#[test]
fn a_kept_round_resumed_since_is_named_as_its_own_record_has_it() {
    for (marker, cleared) in [(true, true), (true, false), (false, true), (false, false)] {
        past_a_kept_round_resumed(marker, cleared, false);
        past_a_kept_round_resumed(marker, cleared, true);
    }
}
