//! The open findings of a round a rewrite left off `HEAD`'s history stay named until a finished
//! round names them: a first run after the rewrite that is killed, stops on a limit, or ends
//! INCOMPLETE keeps their summary in its link, and the run building on it names them again —
//! carrying and judging none (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rebased::{Stop, incomplete, rewritten, stopped};
use common::rounds::{adjudicators, at, commit, drive, link_of, repo, report};
use common::{assert_contains_all, ids};
use craft_review::step;
use serde_json::{Value, json};

/// The summary a link keeps: its round, head and count.
fn kept(run: &Path) -> (Value, Value, Value) {
    let n = &link_of(run)["notCarried"];
    (n["round"].clone(), n["head"].clone(), n["open"].clone())
}

/// The finished run `name` building on the last link, and what it names.
fn finished(repo: &Path, runs: &Path, name: &str, r1: &str) -> Value {
    let s = step::start(&at(repo, runs, name)).unwrap();
    assert_eq!(
        adjudicators(&s),
        0,
        "nothing of round 1 is judged: {:?}",
        ids(&s)
    );
    let done = drive(&runs.join(name), s, &[]);
    let n = &done["reReview"]["notCarried"];
    assert_eq!(
        (
            &done["reReview"]["chained"],
            &n["round"],
            &n["head"],
            &n["open"]
        ),
        (&json!(true), &json!(1), &json!(r1), &json!(3)),
        "{}",
        done["reReview"]
    );
    assert_contains_all(
        &report(&done),
        &[
            &format!(
                "Not carried: 3 open finding(s) (2 Medium+) of round 1 at `{}`",
                r1.get(..12).unwrap()
            ),
            "- **High** `src/lib.rs:1` — X: f returns 1",
        ],
    );
    done
}

/// Once a finished round named them, the next names them no more.
fn named_no_more(repo: &Path, runs: &Path, last: &str) {
    assert!(link_of(&runs.join(last)).get("notCarried").is_none());
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 7 }\n");
    let s = step::start(&at(repo, runs, "after")).unwrap();
    let done = drive(&runs.join("after"), s, &[]);
    assert!(
        done["reReview"].get("notCarried").is_none(),
        "{}",
        done["reReview"]
    );
    assert!(!report(&done).contains("Not carried"));
}

#[test]
fn a_killed_first_run_after_a_rebase_leaves_the_findings_named_by_the_next() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = rewritten(repo.path(), runs.path());
    stopped(repo.path(), runs.path(), "r2", false, false, Stop::Killed);
    let r2 = runs.path().join("r2");
    assert_eq!(kept(&r2), (json!(1), json!(r1), json!(3)));
    assert_eq!(link_of(&r2)["ledger"], json!([]), "named, never carried");
    finished(repo.path(), runs.path(), "r3", &r1);
    named_no_more(repo.path(), runs.path(), "r3");
}

#[test]
fn a_first_run_after_a_rebase_stopped_on_a_limit_leaves_the_findings_named_by_the_next() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = rewritten(repo.path(), runs.path());
    let r2 = runs.path().join("r2");
    stopped(repo.path(), runs.path(), "r2", false, false, Stop::Limit);
    assert_eq!(kept(&r2), (json!(1), json!(r1), json!(3)));
    finished(repo.path(), runs.path(), "r3", &r1);
}

#[test]
fn two_incomplete_runs_after_a_rebase_pass_the_findings_on_to_the_finished_one() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = rewritten(repo.path(), runs.path());
    incomplete(repo.path(), runs.path(), "r2", false);
    assert_eq!(
        kept(&runs.path().join("r2")),
        (json!(1), json!(r1), json!(3))
    );
    stopped(repo.path(), runs.path(), "r3", false, false, Stop::Killed);
    let r3 = runs.path().join("r3");
    assert_eq!(kept(&r3), (json!(1), json!(r1), json!(3)));
    assert_eq!(link_of(&r3)["ledger"], json!([]), "named, never carried");
    finished(repo.path(), runs.path(), "r4", &r1);
    named_no_more(repo.path(), runs.path(), "r4");
}
