//! A round with nothing new since the round it builds on runs no agent at all, gives that round's
//! verdict, at most Warning, and its open findings as it left them, and files no link of its own
//! (realm @nick/craft, node #1054).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rounds::{
    at, clean_round, commit, drive, ended_at_once, found, link_of, repo, report, round_one,
};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The ledger's rows as (title, disposition), sorted: what a round carries, whatever its order.
fn rows(ledger: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = ledger
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let s = |k: &str| r[k].as_str().unwrap().to_owned();
            (s("title"), s("disposition"))
        })
        .collect();
    out.sort();
    out
}

#[test]
fn an_unchanged_round_runs_no_agent_and_keeps_the_prior_verdict_and_findings() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let head = round_one(repo.path(), runs.path());
    let prior = link_of(&runs.path().join("r1"));

    let done = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    ended_at_once(&done);
    // Round 1 was Block: its verdict stands, never a clean Approve of a run that read nothing.
    assert_eq!(done["verdict"], json!("Block"));
    let line = done["line"].as_str().unwrap();
    for want in ["round 1", head.get(..12).unwrap(), "no lens ran"] {
        assert!(line.contains(want), "{want}: {line}");
    }
    let rr = &done["reReview"];
    assert_eq!(
        rr["unchanged"],
        json!({"round": 1, "head": head, "verdict": "Block"})
    );
    assert_eq!(
        (&rr["chained"], &rr["priorRound"]),
        (&json!(true), &json!(1))
    );
    assert_eq!(rr["rescan"], json!(null), "no whole-diff re-read");
    // The open findings stay open as round 1 left them: none resolved, none dropped.
    assert_eq!(rows(&done["ledger"]), rows(&prior["ledger"]));
    assert!(rows(&done["ledger"]).iter().all(|(_, d)| d == "open"));
    // No link of its own: the next round still builds on round 1.
    assert!(!runs.path().join("r2/round.json").exists());
    let said = "this round is not filed for the branch's next round: nothing changed";
    assert!(report(&done).contains(said));
    let text = report(&done);
    assert!(text.contains("NOTHING CHANGED since round 1"), "{text}");
    assert!(text.contains("Still open"), "{text}");
}

#[test]
fn the_round_after_an_unchanged_one_builds_on_the_round_before_it() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    ended_at_once(&step::start(&at(repo.path(), runs.path(), "r2")).unwrap());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(s["round"], json!(2), "{s}");
    let done = drive(&runs.path().join("r3"), s, &[]);
    let prior_run = done["reReview"]["priorRun"].as_str().unwrap();
    assert!(Path::new(prior_run).ends_with("r1"), "{prior_run}");
    assert_eq!(done["reReview"]["unchanged"], json!(null));
}

/// A round that found nothing changed judged no finding, so it counts none as open for long, though
/// the round before it did.
#[test]
fn an_unchanged_round_marks_no_finding_as_long_open() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    for (name, n) in [("r2", 2), ("r3", 3)] {
        let text = format!("pub fn f() -> u8 {{ {n} }}\n");
        commit(repo.path(), "src/lib.rs", &text);
        clean_round(&at(repo.path(), runs.path(), name));
    }
    let of = |run: &str| std::fs::read_to_string(runs.path().join(run).join("report.md")).unwrap();
    let said = ["(open for 3 rounds)", "Stagnation warning"];
    assert!(said.iter().all(|s| of("r3").contains(s)), "{}", of("r3"));

    let done = step::start(&at(repo.path(), runs.path(), "r4")).unwrap();
    ended_at_once(&done);
    let text = report(&done);
    assert!(text.contains("- Still open: **High**"), "{text}");
    for s in ["(open for", "Stagnation warning"] {
        assert!(!text.contains(s), "{s}: {text}");
    }
}

#[test]
fn an_unchanged_delta_from_the_prior_head_ends_the_same_way() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let head = round_one(repo.path(), runs.path());
    let done = step::start(&StartOptions {
        base: Some(head.clone()),
        delta: true,
        light: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    ended_at_once(&done);
    assert_eq!(done["verdict"], json!("Block"));
    assert_eq!(done["reReview"]["unchanged"]["head"], json!(head));
}

/// A run that read nothing approves nothing: it names round 1's Approve and why it gives less,
/// everywhere the verdict goes, however often it is repeated and whatever depth it asks; round 1's
/// own record keeps its Approve.
#[test]
fn a_repeat_of_an_approved_round_gives_at_most_a_warning_and_says_why() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let first = clean_round(&at(repo.path(), runs.path(), "r1"));
    assert_eq!(first["verdict"], json!("Approve"), "{first}");
    let kept = |file: &str| std::fs::read(runs.path().join("r1").join(file)).unwrap();
    let own = ["round.json", "state.json", "report.md"].map(kept);
    for (name, light) in [("r2", false), ("r3", false), ("r4", true)] {
        let done = step::start(&StartOptions {
            light,
            ..at(repo.path(), runs.path(), name)
        })
        .unwrap();
        ended_at_once(&done);
        assert_eq!(done["verdict"], json!("Warning"), "{done}");
        let line = done["line"].as_str().unwrap();
        for want in [
            "Warning — NOTHING CHANGED since round 1",
            "round 1's verdict was Approve",
            "this run read nothing, so it gives at most Warning",
            "`fresh` reads the whole diff again",
        ] {
            assert!(line.contains(want), "{want}: {line}");
        }
        assert!(!line.contains("light"), "{line}");
        assert!(report(&done).contains(line), "{line}");
        let state = std::fs::read_to_string(runs.path().join(name).join("state.json")).unwrap();
        let state: serde_json::Value = serde_json::from_str(&state).unwrap();
        assert_eq!(state["verdict"], json!("Warning"));
        assert!(!runs.path().join(name).join("round.json").exists());
        assert_eq!(done["reReview"]["unchanged"]["round"], json!(1));
        assert_eq!(done["reReview"]["unchanged"]["verdict"], json!("Approve"));
    }
    assert_eq!(["round.json", "state.json", "report.md"].map(kept), own);
}

#[test]
fn a_warning_is_kept_as_it_is_with_no_cap_named() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = at(repo.path(), runs.path(), "r1");
    let medium = [found("Medium", "RS-M", "M: f is unnamed")];
    let first = drive(&r1.run_dir, step::start(&r1).unwrap(), &medium);
    assert_eq!(first["verdict"], json!("Warning"), "{first}");
    let done = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    ended_at_once(&done);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    let line = done["line"].as_str().unwrap();
    assert!(line.contains("round 1's verdict was Warning"), "{line}");
    assert!(!line.contains("at most"), "{line}");
}

/// The cap is of the repeat alone: the fix round after it builds on the round that approved, and a
/// `fresh` run approves again.
#[test]
fn a_repeat_of_an_approved_round_takes_nothing_from_the_rounds_after_it() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    clean_round(&at(repo.path(), runs.path(), "r1"));
    ended_at_once(&step::start(&at(repo.path(), runs.path(), "r2")).unwrap());
    let fresh = clean_round(&StartOptions {
        fresh: true,
        ..at(repo.path(), &runs.path().join("apart"), "fresh")
    });
    assert_eq!(fresh["verdict"], json!("Approve"), "{fresh}");
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let done = clean_round(&at(repo.path(), runs.path(), "r3"));
    assert_eq!(done["round"], json!(2), "{done}");
    let prior = done["reReview"]["priorRun"].as_str().unwrap();
    assert!(Path::new(prior).ends_with("r1"), "{prior}");
    assert_eq!(done["reReview"]["scope"], json!("fixes"), "{done}");
}

/// Everything the ledger carries stays as the round left it, a row its author would have judged
/// again among them: no task, no field lost, no fate decided anew.
#[test]
fn the_ledger_is_carried_whole_whatever_its_rows_say() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    // Round 2 carries a row its author dismissed, a tombstone and an open one.
    let path = runs.path().join("r1/round.json");
    let mut link = link_of(&runs.path().join("r1"));
    link["ledger"][0]["disposition"] = json!("closed");
    link["ledger"][1]["disposition"] = json!("deferred");
    link["ledger"][1]["ownMark"] = json!({"kept": true});
    std::fs::write(&path, link.to_string()).unwrap();
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    drive(&runs.path().join("r2"), s, &[]);
    let left = link_of(&runs.path().join("r2"))["ledger"].clone();

    let done = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    ended_at_once(&done);
    let whole = |l: &Value| {
        let mut rows: Vec<String> = l.as_array().unwrap().iter().map(Value::to_string).collect();
        rows.sort();
        rows
    };
    assert_eq!(whole(&done["ledger"]), whole(&left));
    let text = left.to_string();
    assert!(
        text.contains("ownMark") && text.contains("closed"),
        "{text}"
    );
}

/// The records the last round had, given again, are judged against none of its findings: of the two
/// a light pass left unverified, which a judge would be asked about again, the one a question
/// deferred stays deferred and the other open.
#[test]
fn an_unchanged_round_given_the_records_the_last_one_had_asks_no_judge() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let head = common::remembered::git_out(repo.path(), &["rev-parse", "HEAD"]);
    let given = |name: &str| StartOptions {
        prior_decisions: Some(Ok(json!([{
            "id": "question-abcdef0123", "kind": "question", "title": "retry budget of fetch",
            "body": "decide after the load test", "scope": "src/lib.rs", "deferred": true,
            "commit": head, "line": 1, "lens": "errors", "author": "nick"
        }]))),
        light: true,
        ..at(repo.path(), runs.path(), name)
    };
    let found = [
        common::titled("Low", 1, "retry budget of fetch is unbounded"),
        common::titled("Low", 40, "an unrelated defect"),
    ];
    let first = step::start(&given("r1")).unwrap();
    let (one, asked) =
        common::remembered::drive(&runs.path().join("r1"), first, &found, &json!({}));
    assert!(asked.ids.contains(&"match-judge".to_owned()));
    let disposed: Vec<String> = rows(&one["ledger"]).into_iter().map(|(_, d)| d).collect();
    assert_eq!(disposed, ["open", "deferred"], "{}", one["ledger"]);

    let two = step::start(&given("r2")).unwrap();
    ended_at_once(&two);
    assert_eq!(rows(&two["ledger"]), rows(&one["ledger"]));
    assert_eq!(two["verdict"], one["verdict"]);
}

/// A recall lays the store's own copy over a record it was given: the same given record is still
/// one the round had.
#[test]
fn a_given_record_the_store_holds_in_other_words_is_no_new_one() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let record = |body: &str| {
        json!([{
            "id": "decision-0123456789", "kind": "decision", "title": "g is unnamed on purpose",
            "body": body, "scope": "src/other.rs", "status": "active", "date": "2026-05-01"
        }])
    };
    let recall = json!({
        "backend": "repo", "why": "the .craft/memory directory",
        "decisions": record("the caller wants it, at length")
    });
    let given = |name: &str| StartOptions {
        recall: true,
        prior_decisions: Some(Ok(record("the caller wants it"))),
        ..at(repo.path(), runs.path(), name)
    };
    let first = step::start(&given("r1")).unwrap();
    common::remembered::drive(&runs.path().join("r1"), first, &[], &recall);
    ended_at_once(&step::start(&given("r2")).unwrap());
}

/// A record a round recalled for itself was never given, so a run given none withdraws nothing.
#[test]
fn a_record_a_round_recalled_for_itself_is_no_withdrawn_one() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let recall = json!({
        "backend": "repo", "why": "the .craft/memory directory",
        "decisions": [{
            "id": "decision-0123456789", "kind": "decision", "title": "g is unnamed on purpose",
            "body": "the caller wants it", "scope": "src/other.rs", "status": "active",
            "date": "2026-05-01"
        }]
    });
    let recalling = |name: &str| StartOptions {
        recall: true,
        ..at(repo.path(), runs.path(), name)
    };
    let first = step::start(&recalling("r1")).unwrap();
    common::remembered::drive(&runs.path().join("r1"), first, &[], &recall);
    let state = std::fs::read_to_string(runs.path().join("r1/state.json")).unwrap();
    assert!(state.contains("g is unnamed on purpose"), "recalled");
    ended_at_once(&step::start(&recalling("r2")).unwrap());
}

#[test]
fn asked_to_comment_an_unchanged_round_posts_nothing_and_names_the_run_to_publish() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    let done = step::start(&StartOptions {
        comment: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    ended_at_once(&done);
    let text = report(&done);
    let run = runs.path().join("r1").display().to_string();
    let want = format!("`craft review comment --run {run}`");
    assert!(
        text.contains("nothing was posted") && text.contains(&want),
        "{text}"
    );
}

/// What the report says of a round that read nothing: whose verdict it is, how to read the whole
/// diff again, and nothing of a pass that never ran.
#[test]
fn the_report_of_an_unchanged_round_claims_no_reading_of_its_own() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    let light = StartOptions {
        light: true,
        extra_lenses: Some("off".into()),
        ..at(repo.path(), runs.path(), "r2")
    };
    let done = step::start(&light).unwrap();
    ended_at_once(&done);
    assert_eq!(done["lensScope"], json!("full"));
    let line = done["line"].as_str().unwrap();
    let prior = runs.path().join("r1/report.md").display().to_string();
    for want in [
        "`fullEvery=1`",
        "`fresh`",
        "make no difference here",
        &prior,
    ] {
        assert!(line.contains(want), "{want}: {line}");
    }
    let text = report(&done);
    for wrong in ["LIGHT pass", "is read again", "outside this delta"] {
        assert!(!text.contains(wrong), "{wrong}: {text}");
    }
}
