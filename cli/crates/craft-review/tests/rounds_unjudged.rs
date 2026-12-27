//! A round on the same commit takes over no verdict that rests on a finding nobody judged there: an
//! adjudicator that died or could not tell, like a red team that settled nothing, is asked for
//! again. And a round that leaves no ledger does not count itself among those a finding stayed open
//! for (realm @nick/craft, node #1054).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rounds::{
    adjudicators, at, clean_round, commit, drive, ended_at_once, link_of, read_again, repo, report,
    reviewed, round_one,
};
use common::{assert_contains_all, ids, scout, submit};
use craft_review::step::{self, Said};
use serde_json::{Value, json};

/// An adjudicator's answer of `status` that names no attack.
fn said(status: &str) -> Value {
    json!({"status": status, "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
}

/// Still open, but only Low now: a red team is asked to confirm it.
fn lowered() -> Value {
    let mut a = said("still-open");
    a["attack"] = json!("empty input still slips");
    a["residualSeverity"] = json!("Low");
    a
}

/// The step after `s`, the task `id` answered `answer` as often as the run in `run` asks for it.
fn answered(run: &Path, mut s: Value, id: &str, answer: &Value) -> Value {
    while ids(&s).iter().any(|i| i == id) {
        s = submit(run, json!({id: answer}));
    }
    s
}

/// Rounds 1 and 2: round 2's adjudicator lowers its first finding, naming an attack, and the red
/// team that should confirm the lowering dies.
fn lowering_unconfirmed(repo: &Path, runs: &Path) {
    round_one(repo, runs);
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let r2 = runs.join("r2");
    step::start(&at(repo, runs, "r2")).unwrap();
    let s = submit(
        &r2,
        json!({"scout-rust": scout("small", &["errors"]), "adjudicate-0": lowered(), "adjudicate-1": said("still-open")}),
    );
    let s = answered(&r2, s, "red-team-0", &Value::Null);
    assert_eq!(drive(&r2, s, &[])["verdict"], json!("Block"));
}

/// Round 3, on round 2's commit: the adjudicator of the finding round 2 left unjudged gives
/// `answer`, no judgement.
fn unjudged_again(repo: &Path, runs: &Path, answer: &Value) {
    let r3 = runs.join("r3");
    let s = read_again(
        &at(repo, runs, "r3"),
        "round 2 left an open finding with no judgement that stands: no red team verified the lower severity its adjudicator gave",
    );
    assert_eq!(adjudicators(&s), 2, "{answer}");
    submit(
        &r3,
        json!({"scout-rust": scout("small", &["errors"]), "adjudicate-1": said("still-open")}),
    );
    let s = submit(&r3, json!({"adjudicate-0": answer}));
    let s = answered(&r3, s, "adjudicate-0", answer);
    assert_eq!(drive(&r3, s, &[])["verdict"], json!("Block"), "{answer}");
}

#[test]
fn a_repeat_judges_a_finding_until_a_judge_has_its_word() {
    for (what, answer, cause) in [
        ("dead", Value::Null, "its adjudicator gave no valid answer"),
        (
            "cannot tell",
            said("cannot-tell"),
            "its adjudicator could not tell",
        ),
    ] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        lowering_unconfirmed(repo.path(), runs.path());
        unjudged_again(repo.path(), runs.path(), &answer);

        // Round 4 asks for it still, and says why; judged there, the verdict stands.
        let s = read_again(
            &at(repo.path(), runs.path(), "r4"),
            &format!("round 3 left an open finding with no judgement that stands: {cause}"),
        );
        assert_eq!(adjudicators(&s), 2, "{what}");
        drive(&runs.path().join("r4"), s, &[]);
        ended_at_once(&step::start(&at(repo.path(), runs.path(), "r5")).unwrap());
    }
}

/// The one row of the ledger the run in `run` left that `holds`.
fn row_of(run: &Path, holds: &dyn Fn(&Value) -> bool) -> Value {
    let ledger = link_of(run)["ledger"].clone();
    let mut rows = ledger.as_array().unwrap().iter().filter(|r| holds(r));
    let row = rows.next().unwrap().clone();
    assert!(rows.next().is_none(), "one row: {ledger}");
    row
}

/// The attack a round recorded is handed to the next adjudicator; one that gives no judgement drops
/// it for a mark that says so, never the severity, and a judgement after it takes the mark off.
#[test]
fn a_round_with_no_judgement_drops_the_recorded_attack_and_keeps_the_severity() {
    let attack = "empty input still slips";
    for (answer, mark) in [
        (Value::Null, " — still-open (adjudicator did not run"),
        (
            said("cannot-tell"),
            " — UNVERIFIED (adjudicator could not tell)",
        ),
    ] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        lowering_unconfirmed(repo.path(), runs.path());
        let why = |row: &Value| row["why"].as_str().unwrap().to_owned();
        let recorded = row_of(&runs.path().join("r2"), &|r| why(r).contains(attack));
        assert_eq!(recorded["severity"], json!("High"), "{recorded}");
        let next = |run: &str| row_of(&runs.path().join(run), &|r| r["title"] == recorded["title"]);

        unjudged_again(repo.path(), runs.path(), &answer);
        let asked = std::fs::read_to_string(runs.path().join("r3/tasks/adjudicate-0.md")).unwrap();
        assert!(asked.contains(attack), "{asked}");
        let unjudged = next("r3");
        assert_eq!(unjudged["severity"], json!("High"), "{unjudged}");
        assert_eq!(unjudged["disposition"], json!("open"), "{unjudged}");
        assert!(why(&unjudged).contains(mark), "{unjudged}");
        assert!(!why(&unjudged).contains(attack), "{unjudged}");

        clean_round(&at(repo.path(), runs.path(), "r4"));
        let judged = next("r4");
        assert_eq!(judged["severity"], json!("High"), "{judged}");
        assert_eq!(
            why(&unjudged).split_once(mark).unwrap().0,
            why(&judged),
            "the mark goes, the attack does not come back"
        );
    }
}

/// Round 2 under a red gate, its findings open for two rounds before it, and the step its judges
/// leave: a red team to confirm one of them is lower now.
fn red_gated(repo: &Path, runs: &Path) -> Value {
    reviewed(repo, runs, &|row| {
        if row["severity"] == json!("High") {
            row["roundsOpen"] = json!(2);
        }
    });
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let r2 = runs.join("r2");
    step::start(&at(repo, runs, "r2")).unwrap();
    let mut state = craft_review::state::load(&r2).unwrap();
    state.gate.tracks.push(craft_review::gate::Track {
        profile: "rust".into(),
        status: craft_review::gate::Status::Fail,
        failed_checks: vec!["clippy".into()],
        ..craft_review::gate::Track::default()
    });
    state.exit = state.gate.exit();
    state.tasks.retain(|t| t.id.starts_with("adjudicate-"));
    craft_review::state::save(&r2, &state).unwrap();
    let s = submit(
        &r2,
        json!({"adjudicate-0": lowered(), "adjudicate-1": said("still-open")}),
    );
    assert_eq!(ids(&s), ["red-team-0"]);
    s
}

/// A red-gated round leaves the branch's next round no ledger, whether it finishes or is stopped, so
/// its report names the rounds the ledger before it counts, two, and warns of nothing.
#[test]
fn a_red_gated_round_does_not_count_itself_whether_it_ends_or_is_stopped() {
    for (what, limit, verdict) in [
        ("finished", None, "Block"),
        (
            "stopped",
            Some("You've hit your limit"),
            "Block (INCOMPLETE)",
        ),
    ] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let r2 = runs.path().join("r2");
        let s = red_gated(repo.path(), runs.path());
        let done = if limit.is_some() {
            let stop = Said {
                limit,
                ..Said::default()
            };
            step::submit_with(&r2, None, &stop).unwrap()
        } else {
            drive(&r2, s, &[])
        };
        assert_eq!(done["verdict"], json!(verdict), "{what}: {done}");
        assert!(!r2.join("round.json").exists(), "{what}: files no ledger");
        let text = report(&done);
        assert_contains_all(&text, &["- Still open: **High** `src/lib.rs:1` — Y"]);
        assert!(!text.contains("(open for"), "{what}: {text}");
        assert!(!text.contains("Stagnation warning"), "{what}: {text}");

        // The next round counts itself on top of the same two.
        let r3 = runs.path().join("r3");
        let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
        let done = drive(&r3, s, &[]);
        assert_contains_all(
            &report(&done),
            &["Y: f has no error path (open for 3 rounds)"],
        );
        let rows = link_of(&r3)["ledger"].clone();
        let high = |r: &&Value| r["severity"] == json!("High");
        for row in rows.as_array().unwrap().iter().filter(high) {
            assert_eq!(row["roundsOpen"], json!(3), "{what}: {row}");
        }
    }
}
