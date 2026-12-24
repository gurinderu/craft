//! Over a carried chain, whether the code around an earlier finding changed is asked of the commit
//! the old round really read, so an edit that came with the new base counts as one (realm
//! @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::moved::rebased_over;
use common::rebased::{Stop, stopped};
use common::rounds::{adjudicators, at, commit, drive, ended_at_once, link_of, repo, round_one};
use common::{assert_contains_all, git, ids, lens, prompt_of, scout, submit};
use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

/// A branch over a file the trunk can edit without a conflict, reviewed, then round 1's findings
/// rewritten by `edit`; its head.
fn reviewed(repo: &Path, runs: &Path, edit: &dyn Fn(&mut Value)) -> String {
    let head = round_one(repo, runs);
    let mut link = link_of(&runs.join("r1"));
    for row in link["ledger"].as_array_mut().unwrap() {
        edit(row);
    }
    std::fs::write(runs.join("r1/round.json"), link.to_string()).unwrap();
    head
}

fn rejected(row: &mut Value) {
    row["disposition"] = json!("rejected");
}

fn covered(row: &mut Value) {
    row["disposition"] = json!("covered");
    row["file"] = json!("src/other.rs");
    row["coveredBy"] = json!("rule-1");
    row["ruleBasis"] = json!("digest");
}

#[test]
fn a_dismissed_finding_is_checked_against_the_commit_the_old_round_read() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    let r1 = reviewed(d, runs.path(), &rejected);
    let image = rebased_over(d, "src/other.rs", "pub fn g() -> bool { true }\n");
    let s = step::start(&at(d, runs.path(), "r2")).unwrap();
    assert_eq!(ids(&s), ["carry-0", "carry-1"]);
    let prompt = prompt_of(&s["tasks"][0]);
    // Two dots: the old head's own tree, not where it and HEAD meet, whose diff would show the
    // branch's old commits too and hide a change taken back since.
    assert_contains_all(
        &prompt,
        &[&format!("git diff '{r1}'..HEAD -- 'src/lib.rs'")],
    );
    assert!(!prompt.contains(&image), "{prompt}");
}

/// A rule's cover holds with no judge only while its file is as the old round read it: an edit the
/// new base brought ends that, though no commit of the branch touched the file.
#[test]
fn a_cover_whose_file_the_new_base_changed_is_judged() {
    for (file, judged) in [("src/other.rs", 2), ("notes.txt", 0)] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let d = repo.path();
        reviewed(d, runs.path(), &covered);
        rebased_over(d, file, "pub fn g() -> bool { true }\n");
        let s = step::start(&at(d, runs.path(), "r2")).unwrap();
        if judged == 0 {
            ended_at_once(&s);
        } else {
            assert_eq!(adjudicators(&s), judged, "{file}: {s}");
        }
    }
}

/// A carried round that stops leaves a link the next round builds on; what stands between the old
/// head and the new history no commit of it covers, so a dismissed finding is judged, not retired.
#[test]
fn a_carried_round_that_stops_leaves_its_findings_to_judges() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    reviewed(d, runs.path(), &rejected);
    let image = rebased_over(d, "src/other.rs", "pub fn g() -> bool { true }\n");
    commit(d, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    stopped(d, runs.path(), "r2", false, false, Stop::Killed);
    let link = link_of(&runs.path().join("r2"));
    assert_eq!((&link["round"], &link["from"]), (&json!(2), &json!(image)));
    let s = step::start(&at(d, runs.path(), "r3")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0", "adjudicate-1"]);
}

/// Round 1's two findings, the second covered by a project rule, the first left open.
fn one_covered(repo: &Path, runs: &Path) {
    reviewed(repo, runs, &|row| {
        if row["title"].as_str().unwrap().starts_with('Y') {
            covered(row);
        }
    });
}

/// The run `asked` driven to its end; what its link holds of the finding a rule covered.
fn cover_left(asked: &StartOptions) -> Value {
    let s = step::start(asked).unwrap();
    assert_eq!(adjudicators(&s), 1, "the open one alone: {s}");
    drive(&asked.run_dir, s, &[]);
    let link = link_of(&asked.run_dir);
    let rows = link["ledger"].as_array().unwrap();
    let row = rows
        .iter()
        .find(|r| r["title"].as_str().unwrap().starts_with('Y'));
    row.unwrap()["disposition"].clone()
}

/// A round with nothing but a rebase recalls no record, so none is missing: a rule's cover stands
/// whether or not another finding is judged beside it. A run given its records settles it by them.
#[test]
fn a_cover_is_not_let_go_by_a_round_that_recalls_nothing() {
    for (given, left) in [(None, "covered"), (Some(json!([])), "open")] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let d = repo.path();
        one_covered(d, runs.path());
        rebased_over(d, "notes.txt", "n\n");
        let asked = StartOptions {
            recall: given.is_none(),
            prior_decisions: given.clone().map(Ok),
            ..at(d, runs.path(), "r2")
        };
        assert_eq!(cover_left(&asked), json!(left), "given: {given:?}");
    }
}

/// The run `name` driven to its end with every carry-check dead: the finished step.
fn unanswered(repo: &Path, runs: &Path, name: &str) -> Value {
    let s = step::start(&at(repo, runs, name)).unwrap();
    drive_checks(&runs.join(name), s, None)
}

/// The run in `run` driven from `s` to its end, every carry-check answering `check`, or dead.
fn drive_checks(run: &Path, mut s: Value, check: Option<&Value>) -> Value {
    while s["done"] == json!(false) {
        let mut answers = Map::new();
        for id in ids(&s) {
            if id.starts_with("scout-") {
                answers.insert(id, scout("small", &["errors"]));
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                let name = rest.split('-').next().unwrap().to_owned();
                answers.insert(id, lens(&name, &[]));
            } else {
                assert!(id.starts_with("carry-"), "{id}");
                answers.extend(check.map(|c| (id, c.clone())));
            }
        }
        s = submit(run, Value::Object(answers));
    }
    s
}

/// A carried round may finish though the agent asked about a dismissed finding never answered: the
/// commit that question starts at goes with the link, so what the new base changed is not lost to
/// the next round, which, finding it off its history, sends the finding to a judge.
#[test]
fn a_dismissed_finding_left_unanswered_after_a_rebase_is_judged_next_round() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    let r1 = reviewed(d, runs.path(), &rejected);
    rebased_over(d, "src/other.rs", "pub fn g() -> bool { true }\n");
    let done = unanswered(d, runs.path(), "r2");
    assert!(
        !done["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{done}"
    );
    let link = link_of(&runs.path().join("r2"));
    assert_eq!(link.get("incomplete"), None, "{link}");
    assert_eq!(link["carryFrom"], json!(r1));
    commit(d, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&at(d, runs.path(), "r3")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0", "adjudicate-1"]);
}

/// The same with no rebase of that commit: the question starts again where it did, not past what it
/// never saw, also when the chain is carried over a rewrite of the commits after it.
#[test]
fn a_dismissed_finding_left_unanswered_is_asked_of_the_same_commit_again() {
    for reworded in [false, true] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let d = repo.path();
        let r1 = reviewed(d, runs.path(), &rejected);
        commit(d, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
        unanswered(d, runs.path(), "r2");
        if reworded {
            git(d, &["commit", "-q", "--amend", "-m", "reworded"]);
            // Else round 1, still on the history, is the one to build on.
            std::fs::remove_file(runs.path().join("r1/round.json")).unwrap();
        }
        commit(d, "src/other.rs", "pub fn g() -> bool { true }\n");
        let s = step::start(&at(d, runs.path(), "r3")).unwrap();
        assert_eq!(ids(&s), ["scout-rust", "carry-0", "carry-1"], "{reworded}");
        let asks = format!("git diff '{r1}'..HEAD -- 'src/lib.rs'");
        assert_contains_all(&prompt_of(&s["tasks"][1]), &[&asks]);
        let state = std::fs::read_to_string(runs.path().join("r3/state.json")).unwrap();
        let state: Value = serde_json::from_str(&state).unwrap();
        let rebased = state["chain"]["prior"].get("rebased");
        assert_eq!(rebased.is_some(), reworded, "{state}");
        // Answered, the next round starts at the head this one read.
        let unchanged = json!({"changed": false, "reason": "untouched"});
        drive_checks(&runs.path().join("r3"), s, Some(&unchanged));
        assert_eq!(link_of(&runs.path().join("r3")).get("carryFrom"), None);
    }
}
