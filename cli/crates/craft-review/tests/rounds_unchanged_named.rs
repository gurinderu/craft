//! A round with nothing new since the one it builds on, beside the open findings a chain names
//! without carrying: it keeps a verdict only of a round it may build on, names what no finished
//! round has named yet, never the findings whose verdict it keeps, and, filing no link, takes no
//! name from the next run (realm @nick/craft, nodes #1054, #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rebased::{
    Stop, chain_named, incomplete, names_once, names_round_one, rewrite, rewritten, stopped,
};
use common::restart::{finished, package, red, red_fresh};
use common::rounds::{
    at, clean_round, commit, drive, ended_at_once, found, link_of, read_again, report, round_one,
};
use common::{git, ids};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The plain run `name`, which must find nothing changed since the round in `prior` and name
/// nothing: its step.
#[track_caller]
fn repeats(repo: &Path, runs: &Path, name: &str, prior: &str) -> Value {
    let done = step::start(&at(repo, runs, name)).unwrap();
    ended_at_once(&done);
    let run = done["reReview"]["priorRun"].as_str().unwrap();
    assert!(Path::new(run).ends_with(prior), "{run}");
    assert_eq!(chain_named(&done), [], "{done}");
    assert!(!report(&done).contains("Not carried"), "{}", report(&done));
    assert!(!runs.join(name).join("round.json").exists());
    done
}

/// The plain run `name`, which must read the whole branch as a first review of a new
/// chain, keeping no round's verdict: its step and its report.
#[track_caller]
fn reads_first(repo: &Path, runs: &Path, name: &str) -> (Value, String) {
    let s = step::start(&at(repo, runs, name)).unwrap();
    assert_eq!(s["done"], json!(false), "{s}");
    assert!(ids(&s).iter().any(|id| id.starts_with("scout-")), "{s}");
    let done = drive(&runs.join(name), s, &[]);
    let rr = &done["reReview"];
    assert_eq!(rr["unchanged"], json!(null), "{rr}");
    assert_eq!(rr["chained"], json!(false), "{rr}");
    let text = report(&done);
    assert!(!text.contains("NOTHING CHANGED"), "{text}");
    (done, text)
}

/// The `fresh` delta `name` from `base`, a round's head.
fn delta(repo: &Path, runs: &Path, name: &str, base: &str) -> StartOptions {
    StartOptions {
        fresh: true,
        delta: true,
        base: Some(base.to_owned()),
        ..at(repo, runs, name)
    }
}

/// That delta, which must find nothing changed since the round at `base`: its step and its report.
#[track_caller]
fn joins_unchanged(repo: &Path, runs: &Path, name: &str, base: &str) -> (Value, String) {
    let done = step::start(&delta(repo, runs, name, base)).unwrap();
    ended_at_once(&done);
    assert_eq!(done["reReview"]["joined"], json!(true), "{done}");
    assert_eq!(done["reReview"]["unchanged"]["head"], json!(base), "{done}");
    assert!(!runs.join(name).join("round.json").exists());
    let text = report(&done);
    (done, text)
}

/// That delta, which must read the whole branch, as a red gate has ended a run on `base` since the
/// round there: its step and its report.
#[track_caller]
fn joins_and_reads(repo: &Path, runs: &Path, name: &str, base: &str) -> (Value, String) {
    let asked = delta(repo, runs, name, base);
    let s = read_again(&asked, "was ended by a red gate");
    let done = drive(&asked.run_dir, s, &[]);
    assert_eq!(done["reReview"]["joined"], json!(true), "{done}");
    let text = report(&done);
    (done, text)
}

/// Round 1 rewritten away, a finished round that names it: the repeat of that round has no name
/// left to give, and shows that round's own findings as its own, not as ones nobody judged.
#[test]
fn a_repeat_of_a_round_that_named_the_old_chain_names_nothing() {
    let (repo, runs) = (package(), tempfile::tempdir().unwrap());
    let (repo, runs) = (repo.path(), runs.path());
    let r1 = rewritten(repo, runs);
    let high = [found("High", "RS-V", "V: f truncates")];
    let (done, text) = finished(repo, runs, "r2", false, &high);
    names_round_one(&done, &text, &r1);
    let done = repeats(repo, runs, "r3", "r2");
    assert_eq!(done["verdict"], json!("Block"), "{done}");
    let text = report(&done);
    assert_eq!(text.matches("V: f truncates").count(), 1, "{text}");
    assert!(text.contains("- Still open: **High**"), "{text}");
}

/// A round still running on a head the branch is then rewritten from finishes last, after a red
/// `fresh` run on an earlier commit filed its marker, so no run has named it. A `fresh` delta that
/// steps over the marker to the reviewed round, nothing changed since, names it; and as that delta
/// files nothing, the next plain run, which reads, names it still.
#[test]
fn an_unchanged_delta_past_a_marker_names_a_late_round_and_leaves_it_to_the_next_run() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let slow = step::start(&at(repo, runs, "r1")).unwrap();
    rewrite(repo, "feat: add f, reworded");
    let head = commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    clean_round(&at(repo, runs, "r2"));
    git(repo, &["reset", "-q", "--hard", "HEAD~1"]);
    red_fresh(repo, runs, "r3", gate.path());
    git(repo, &["reset", "-q", "--hard", &head]);
    let high = [found("High", "RS-V", "V: f truncates")];
    let late = drive(&runs.join("r1"), slow, &high)["head"].clone();

    let named = |done: &Value, text: &str| {
        assert_eq!(chain_named(done), [(json!(1), late.clone(), json!(1))]);
        names_once(text, &[(1, late.as_str().unwrap())]);
        assert_eq!(text.matches("V: f truncates").count(), 1, "{text}");
    };
    let (done, text) = joins_unchanged(repo, runs, "r4", &head);
    named(&done, &text);
    let (done, text) = reads_first(repo, runs, "r5");
    named(&done, &text);
    repeats(repo, runs, "r6", "r5");
}

/// The same with the marker on the very commit the delta joins: the delta reads the branch, names
/// the late round as the marker's run did not see it, and, filing its round, ends the names.
#[test]
fn a_delta_past_a_marker_on_the_same_commit_reads_and_names_a_late_round() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let slow = step::start(&at(repo, runs, "r1")).unwrap();
    rewrite(repo, "feat: add f, reworded");
    let r2 = clean_round(&at(repo, runs, "r2"))["head"].clone();
    red_fresh(repo, runs, "r3", gate.path());
    let high = [found("High", "RS-V", "V: f truncates")];
    let late = drive(&runs.join("r1"), slow, &high)["head"].clone();
    let (done, text) = joins_and_reads(repo, runs, "r4", r2.as_str().unwrap());
    assert_eq!(chain_named(&done), [(json!(1), late.clone(), json!(1))]);
    names_once(&text, &[(1, late.as_str().unwrap())]);
    repeats(repo, runs, "r5", "r4");
}

/// A red `fresh` run on the commit a finished round had approved: the next plain run reads the
/// branch, never keeping the verdict of the round before the marker.
#[test]
fn a_run_past_a_marker_on_the_same_commit_does_not_keep_the_verdict_before_it() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let done = clean_round(&at(repo, runs, "r1"));
    assert_eq!(done["verdict"], json!("Approve"), "{done}");
    red_fresh(repo, runs, "r2", gate.path());
    let (done, _) = reads_first(repo, runs, "r3");
    assert_eq!(chain_named(&done), []);
    repeats(repo, runs, "r4", "r3");
}

/// The same with findings open before the marker: the run that reads names them from it, and the
/// repeat of that run keeps its verdict and names nothing.
#[test]
fn a_run_past_a_marker_on_the_same_commit_names_what_it_kept() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let r1 = round_one(repo, runs);
    red_fresh(repo, runs, "r2", gate.path());
    let (done, text) = reads_first(repo, runs, "r3");
    names_round_one(&done, &text, &r1);
    names_once(&text, &[(1, &r1)]);
    let kept = repeats(repo, runs, "r4", "r3");
    assert_eq!(kept["reReview"]["unchanged"]["verdict"], done["verdict"]);
}

/// A `fresh` delta from the head of the round before a marker on the same commit: it reads the
/// branch and judges that round's findings, so it does not name them as ones nobody judged, though
/// the marker kept them; the next plain run keeps its verdict.
#[test]
fn a_delta_past_a_marker_on_the_same_commit_judges_the_round_it_joins_and_does_not_name_it() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    let (repo, runs) = (repo.path(), runs.path());
    let r1 = round_one(repo, runs);
    let marker = red_fresh(repo, runs, "r2", gate.path());
    assert_eq!(marker["notCarried"]["head"], json!(r1), "{marker}");
    let (done, text) = joins_and_reads(repo, runs, "r3", &r1);
    assert_eq!(done["verdict"], json!("Block"), "{done}");
    assert_eq!(chain_named(&done), [], "{done}");
    assert!(!text.contains("Not carried"), "{text}");
    assert!(text.contains("- Still open: **High**"), "{text}");
    repeats(repo, runs, "r4", "r3");
}

/// An INCOMPLETE link that keeps the old chain's names — of a run stopped, or of one that ended
/// with that verdict —, then the same commit again: the run reads, naming them; once it has
/// finished, the next repeat keeps its verdict and names nothing.
#[test]
fn a_repeat_of_an_unfinished_round_reads_and_names_what_its_link_kept() {
    for stop in [Some(Stop::Killed), Some(Stop::Limit), None] {
        let (repo, runs) = (package(), tempfile::tempdir().unwrap());
        let (repo, runs) = (repo.path(), runs.path());
        let r1 = rewritten(repo, runs);
        match stop {
            Some(stop) => stopped(repo, runs, "r2", false, false, stop),
            None => drop(incomplete(repo, runs, "r2", false)),
        }
        let link = link_of(&runs.join("r2"));
        assert_eq!(link["incomplete"], json!(true), "{link}");
        assert_eq!(link["notCarried"]["head"], json!(r1), "{link}");
        let (done, text) = finished(repo, runs, "r3", false, &[]);
        assert_eq!(done["reReview"]["unchanged"], json!(null), "{done}");
        assert_eq!(done["reReview"]["chained"], json!(true), "{done}");
        assert_ne!(done["lensRounds"], json!([]), "{done}");
        let why = done["reReview"]["rescan"].as_str().unwrap();
        assert!(why.contains("ended INCOMPLETE"), "{why}");
        names_round_one(&done, &text, &r1);
        names_once(&text, &[(1, &r1)]);
        repeats(repo, runs, "r4", "r3");
    }
}

/// The tree a finished round read, under a new commit: the run reads the whole diff as a first
/// review and names the old chain's open findings; its own repeat keeps its verdict.
#[test]
fn the_same_tree_under_a_new_commit_is_read_whole_and_the_old_chain_named() {
    let (repo, runs) = (package(), tempfile::tempdir().unwrap());
    let (repo, runs) = (repo.path(), runs.path());
    let r1 = round_one(repo, runs);
    repeats(repo, runs, "r2", "r1");
    rewrite(repo, "feat: add f, reworded");
    let (done, text) = reads_first(repo, runs, "r3");
    names_round_one(&done, &text, &r1);
    names_once(&text, &[(1, &r1)]);
    let kept = repeats(repo, runs, "r4", "r3");
    assert_eq!(kept["reReview"]["unchanged"]["verdict"], done["verdict"]);
}
