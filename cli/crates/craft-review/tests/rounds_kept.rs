//! A caught finding is not lost between a branch's rounds (realm @nick/craft, node #982): a `fresh`
//! delta from a round's head continues the branch's chain; a `fresh` run that starts its own names
//! the open findings it leaves behind; and a delta names the earlier findings outside its diff.
mod common;

use common::rounds::{adjudicators, at, commit, drive, found, repo, report, round_one};
use common::{assert_contains_all, ids, prompt_of};
use craft_review::step::{self, StartOptions};
use serde_json::json;

#[test]
fn a_fresh_delta_from_a_rounds_head_continues_its_chain() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&StartOptions {
        base: Some(r1.get(..10).unwrap().to_owned()),
        fresh: true,
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    assert_eq!(adjudicators(&s), 2, "{:?}", ids(&s));
    let done = drive(&runs.path().join("r2"), s, &[]);
    let rr = &done["reReview"];
    assert_eq!(
        (
            &done["round"],
            &rr["chained"],
            &rr["joined"],
            &rr["stillOpen"]
        ),
        (&json!(2), &json!(true), &json!(true), &json!(2)),
        "{rr}"
    );
    assert_eq!(
        done["verdict"],
        json!("Block"),
        "the still-open High holds it"
    );
    let text = report(&done);
    assert_contains_all(
        &text,
        &[
            "`fresh` was asked, but this delta starts at the head of a round of this branch, so it continues the branch's chain from its newest round, round 1,",
        ],
    );
    // Its delta read `src/lib.rs`, where every earlier finding sits: none is named outside it.
    assert!(
        !text.contains("Earlier findings outside this delta"),
        "{text}"
    );
}

#[test]
fn a_fresh_run_names_the_open_findings_it_does_not_carry() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&StartOptions {
        fresh: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    assert_eq!(ids(&s), ["scout-rust"], "nothing of round 1 is judged");
    let done = drive(&runs.path().join("r2"), s, &[]);
    let n = &done["reReview"]["notCarried"];
    assert_eq!(
        (&n["round"], &n["head"], &n["open"]),
        (&json!(1), &json!(r1), &json!(3)),
        "{n}"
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
            &format!(
                "Not carried: 3 open finding(s) (2 Medium+) of round 1 at `{}`",
                r1.get(..12).unwrap()
            ),
            "- **High** `src/lib.rs:1` — X: f returns 1",
            "- **High** `src/lib.rs:1` — Y: f has no error path",
        ],
    );
}

#[test]
fn a_delta_names_the_earlier_findings_outside_its_diff() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 0 }\n");
    let s = step::start(&StartOptions {
        base: Some(r1),
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(&runs.path().join("r2"), s, &[]);
    assert_eq!(done["reReview"]["chained"], json!(true));
    assert_contains_all(
        &report(&done),
        &[
            "Earlier findings outside this delta, not re-read by its lenses (3):",
            "- **High** `src/lib.rs:1` — X: f returns 1",
        ],
    );
}

/// A `fresh` delta from an older round's head continues the branch's newest round, not the older
/// one: the newer round's open findings are judged too, and its lenses read from the base asked.
#[test]
fn a_fresh_delta_from_an_older_rounds_head_continues_the_newest_round() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let new = found("High", "RS-N", "N: a new one in round 2");
    let done = drive(&runs.path().join("r2"), s, std::slice::from_ref(&new));
    assert_eq!(done["round"], json!(2));
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = step::start(&StartOptions {
        base: Some(r1.clone()),
        fresh: true,
        delta: true,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    assert_eq!(
        adjudicators(&s),
        3,
        "round 2's own finding is judged too: {:?}",
        ids(&s)
    );
    assert_contains_all(
        &prompt_of(&s["tasks"][0]),
        &[&format!("git diff --stat '{r1}'...HEAD")],
    );
    let done = drive(&runs.path().join("r3"), s, &[]);
    let rr = &done["reReview"];
    assert_eq!(
        (&done["round"], &rr["priorRound"], &rr["joined"]),
        (&json!(3), &json!(2), &json!(true)),
        "{rr}"
    );
}

/// A fresh delta from a round's head continues that round's chain even when a red-gated fresh run
/// left a restart marker after it: the marker read nothing, so its round's findings are judged.
#[test]
fn a_fresh_delta_from_a_rounds_head_steps_past_a_newer_restart_marker() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    let head = commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let one = runs.path().join("r1/round.json");
    let mut marker: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&one).unwrap()).unwrap();
    let later = marker["startedAtMs"].as_u64().unwrap() + 1000;
    marker["startedAtMs"] = json!(later);
    marker["head"] = json!(head);
    marker["ledger"] = json!([]);
    marker["restart"] = json!(true);
    std::fs::create_dir(runs.path().join("marker")).unwrap();
    std::fs::write(runs.path().join("marker/round.json"), marker.to_string()).unwrap();
    let s = step::start(&StartOptions {
        base: Some(r1),
        fresh: true,
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    assert_eq!(adjudicators(&s), 2, "{:?}", ids(&s));
}

/// A `fresh` delta whose base is the head of no round starts a chain of its own, naming the open
/// findings of the round it leaves behind.
#[test]
fn a_fresh_delta_from_no_rounds_head_starts_its_own_chain() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    let between = commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 0 }\n");
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&StartOptions {
        base: Some(between),
        fresh: true,
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    assert_eq!(adjudicators(&s), 0, "{:?}", ids(&s));
    let done = drive(&runs.path().join("r2"), s, &[]);
    let rr = &done["reReview"];
    assert_eq!(
        (&done["round"], &rr["chained"], &rr["notCarried"]["open"]),
        (&json!(1), &json!(false), &json!(3)),
        "{rr}"
    );
}
