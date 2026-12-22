//! A branch rewritten under its chain (a rebase, a force-push): the run starts a new chain, but
//! names the open findings of the round it left off `HEAD`'s history rather than drop them
//! unsaid (realm @nick/craft, node #1059).
mod common;

use common::rounds::{at, drive, link_of, repo, report, round_one};
use common::{assert_contains_all, git, ids};
use craft_review::step;
use serde_json::json;

#[test]
fn a_run_after_a_rebase_names_the_open_findings_of_the_round_off_its_history() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    std::fs::write(repo.path().join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(
        repo.path(),
        &["commit", "--amend", "-qam", "feat: add f, rewritten"],
    );
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    assert_eq!(ids(&s), ["scout-rust"], "nothing of round 1 is judged");
    let done = drive(&runs.path().join("r2"), s, &[]);
    let rr = &done["reReview"];
    assert_eq!(
        (&done["round"], &rr["chained"]),
        (&json!(1), &json!(false)),
        "{rr}"
    );
    let reason = rr["reason"].as_str().unwrap();
    assert_contains_all(
        reason,
        &[
            "not on HEAD's history",
            "a rebase, a force-push, or a reused branch name",
            "open findings were not judged",
        ],
    );
    let n = &rr["notCarried"];
    assert_eq!(
        (&n["round"], &n["head"], &n["open"]),
        (&json!(1), &json!(r1), &json!(3)),
        "{n}"
    );
    assert_eq!(
        n["run"],
        json!(runs.path().join("r1").display().to_string())
    );
    let titles: Vec<&str> = n["severe"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["X: f returns 1", "Y: f has no error path"]);
    assert_contains_all(
        &report(&done),
        &[
            &format!("a first review ({reason})"),
            &format!(
                "Not carried: 3 open finding(s) (2 Medium+) of round 1 at `{}`",
                r1.get(..12).unwrap()
            ),
            "- **High** `src/lib.rs:1` — X: f returns 1",
            "- **High** `src/lib.rs:1` — Y: f has no error path",
        ],
    );
    // Named, not carried: the new chain's first link holds none of the old round's findings.
    assert_eq!(link_of(&runs.path().join("r2"))["ledger"], json!([]));
}
