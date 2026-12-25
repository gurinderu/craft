//! When a round settles the findings a project rule covered in the round before: always when it goes
//! on to its lenses or its recall was due, by the records it has; one that ended before its scouts,
//! only by a list that is the launcher's whole recall, each cover standing without one (realm
//! @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::moved::rebased_over;
use common::remembered;
use common::restart::{package, red};
use common::rounds::{adjudicators, at, commit, covered, drive, link_of, repo, reviewed};
use common::{git, ids, titled};
use craft_review::gate::GateSetup;
use craft_review::state::{self, RunState, TaskKind, TaskState};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// What stands between the two rounds.
type Change = fn(&Path);
/// What is made of the second round's state once it has started.
type Edit = fn(&mut RunState);
/// What the second round knows of the project's memory: whether it recalls, the launcher's list, as
/// it was read, and why the launcher says that list is not whole.
type Known = (bool, Option<Result<Value, String>>, Option<&'static str>);

/// The round after one that left `X` open and `Y` covered by a rule, `change` made between them,
/// knowing `known`: started, its state then edited by `edit`, and driven to its end, its recall
/// finding no record. How the covered finding was left, and whether a recall was due.
fn cover_left(change: &dyn Fn(&Path), known: Known, edit: &dyn Fn(&mut RunState)) -> (Value, bool) {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    reviewed(d, runs.path(), &|row| {
        if row["title"].as_str().unwrap().starts_with('Y') {
            covered(row);
        }
    });
    change(d);
    let asked = knowing(known, at(d, runs.path(), "r2"));
    let s = step::start(&asked).unwrap();
    let due = ids(&s).contains(&"memory-recall".to_owned());
    let judged = adjudicators(&s) == 1 || ids(&s).contains(&"touched".to_owned());
    assert!(judged, "the open one is judged, the covered one not: {s}");
    let mut run = state::load(&asked.run_dir).unwrap();
    edit(&mut run);
    state::save(&asked.run_dir, &run).unwrap();
    let s = json!({"done": false, "tasks": pending(&run)});
    drive(&asked.run_dir, s, &[]);
    (disposition(&asked.run_dir, 'Y'), due)
}

/// `asked`, knowing `known`.
fn knowing((recall, records, degraded): Known, asked: StartOptions) -> StartOptions {
    StartOptions {
        recall,
        prior_decisions: records,
        recall_degraded: degraded.map(str::to_owned),
        ..asked
    }
}

/// The pending tasks of `run`, by id.
fn pending(run: &RunState) -> Value {
    let pending = run.tasks.iter().filter(|t| t.state == TaskState::Pending);
    pending.map(|t| json!({"id": t.id})).collect()
}

/// How the link of the run in `run` holds the finding whose title starts with `title`.
fn disposition(run: &Path, title: char) -> Value {
    left_in(&link_of(run)["ledger"], title)
}

/// How `ledger` holds that finding.
fn left_in(ledger: &Value, title: char) -> Value {
    let rows = ledger.as_array().unwrap();
    let of = |r: &&Value| r["title"].as_str().unwrap().starts_with(title);
    rows.iter().find(of).unwrap()["disposition"].clone()
}

fn rebase(repo: &Path) {
    rebased_over(repo, "notes.txt", "n\n");
}

/// A fix commit no lens reads.
fn inert(repo: &Path) {
    std::fs::write(repo.join("Cargo.lock"), "version = 4\n").unwrap();
    git(repo, &["add", "."]);
    git(repo, &["commit", "-qm", "fix: lock"]);
}

fn fix(repo: &Path) {
    commit(repo, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
}

/// A list of one record that is not the rule: a rejection read from a pull request's thread.
#[expect(clippy::unnecessary_wraps, reason = "a list as the host read it")]
fn another() -> Option<Result<Value, String>> {
    Some(Ok(
        json!([{"kind": "decision", "title": "g is unnamed", "scope": "src/other.rs", "body": "b",
            "date": "2026-05-01", "author": "a", "links": []}]),
    ))
}

/// A list the host could not read.
#[expect(clippy::unnecessary_wraps, reason = "a list as the host read it")]
fn unread() -> Option<Result<Value, String>> {
    Some(Err("no such file".into()))
}

/// A round that ends before its scouts recalls nothing, whatever ended it: a cover beside an open
/// finding stands, also when records were passed to add to the recall, when the launcher's list could
/// not be read or is no list, and when the launcher says it is not whole. A list that is the whole
/// recall settles it.
#[test]
fn a_round_ended_before_its_scouts_settles_a_cover_only_by_a_whole_list() {
    let changes: [(&str, Change); 2] = [("a rebase", rebase), ("an inert fix", inert)];
    let empty = || Some(Ok(json!([])));
    let mut wrong = Vec::new();
    for (what, change) in changes {
        let known: [(Known, &str); 9] = [
            ((true, None, None), "covered"),
            ((true, another(), None), "covered"),
            ((false, None, None), "covered"),
            ((false, unread(), None), "covered"),
            ((false, Some(Ok(json!({}))), None), "covered"),
            ((false, empty(), Some("cut short")), "covered"),
            ((false, another(), Some("cut short")), "covered"),
            ((false, another(), None), "open"),
            ((false, empty(), None), "open"),
        ];
        for (known, left) in known {
            let case = format!("{what}, knowing {known:?}");
            let got = cover_left(&change, known, &|_| ());
            if got != (json!(left), false) {
                wrong.push((case, got));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A round its red gate ended read nothing either; it leaves no link, only its own ledger.
#[test]
fn a_round_its_red_gate_ended_settles_a_cover_only_by_a_whole_list() {
    let gate = red();
    for (records, left) in [(None, "covered"), (Some(json!([])), "open")] {
        let (repo, runs) = (package(), tempfile::tempdir().unwrap());
        let d = repo.path();
        reviewed(d, runs.path(), &|row| {
            if row["title"].as_str().unwrap().starts_with('Y') {
                covered(row);
            }
        });
        fix(d);
        let asked = StartOptions {
            gate: Some(GateSetup {
                path: Some(gate.path().into()),
                ..GateSetup::default()
            }),
            prior_decisions: records.map(Ok),
            ..at(d, runs.path(), "r2")
        };
        let done = drive(&asked.run_dir, step::start(&asked).unwrap(), &[]);
        let line = done["line"].as_str().unwrap();
        assert!(line.contains("mechanical gate is red"), "{line}");
        assert_eq!(left_in(&done["ledger"], 'Y'), json!(left), "{done}");
    }
}

/// What a round told not to recall may know that holds no rule: nothing, a list no one could read,
/// a launcher's recall that failed, an empty list.
fn no_rule() -> [Known; 4] {
    [
        (false, None, None),
        (false, unread(), None),
        (false, None, Some("no private transfer")),
        (false, Some(Ok(json!([]))), None),
    ]
}

/// A round that goes on to its lenses settles a cover by the records in hand, though it was told not
/// to recall and has none.
#[test]
fn a_fix_round_told_not_to_recall_settles_a_cover_by_the_records_in_hand() {
    for known in no_rule() {
        let case = format!("{known:?}");
        let got = cover_left(&fix, known, &|_| ());
        assert_eq!(got, (json!("open"), false), "{case}");
    }
}

/// Nor does a whole reading approve over a cover whose rule it does not know.
#[test]
fn a_whole_reading_told_not_to_recall_does_not_approve_over_a_cover() {
    for known in no_rule() {
        let case = format!("{known:?}");
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let d = repo.path();
        reviewed(d, runs.path(), &|row| {
            covered(row);
            row["tier"] = json!("confirmed");
        });
        fix(d);
        let asked = StartOptions {
            full_every: 1,
            ..at(d, runs.path(), "r2")
        };
        let asked = knowing(known, asked);
        let done = drive(&asked.run_dir, step::start(&asked).unwrap(), &[]);
        assert_eq!(done["verdict"], json!("Block"), "{case}: {done}");
        assert_eq!(disposition(&asked.run_dir, 'Y'), json!("open"), "{case}");
    }
}

/// A recall that was due settles a cover by what it brought: none of its rules, though it failed or
/// the run was ended after it was asked.
#[test]
fn a_recall_that_was_due_settles_a_cover_whatever_came_of_it() {
    let died = |run: &mut RunState| {
        let recall = |t: &&mut state::Task| matches!(t.kind, TaskKind::Recall { .. });
        run.tasks.iter_mut().find(recall).unwrap().state = TaskState::Failed;
    };
    let ended = |run: &mut RunState| {
        run.exit = Some(craft_review::coverage::Exit {
            verdict: "Warning (nothing to review)".into(),
            line: "ended".into(),
            not_run: None,
            listed: None,
        });
        run.tasks
            .retain(|t| !matches!(t.kind, TaskKind::Scout { .. }));
    };
    let edits: [(&str, Edit); 3] = [("answered", |_| ()), ("died", died), ("ended later", ended)];
    for (what, edit) in edits {
        let got = cover_left(&fix, (true, None, None), &edit);
        assert_eq!(got, (json!("open"), true), "{what}");
    }
}

/// With nothing else to judge the run ends at once, and a whole list settles its covers all the
/// same.
#[test]
fn a_whole_list_settles_a_cover_with_nothing_else_to_judge() {
    for (records, left) in [(None, "covered"), (Some(json!([])), "open")] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let d = repo.path();
        reviewed(d, runs.path(), &covered);
        rebase(d);
        let asked = StartOptions {
            prior_decisions: records.map(Ok),
            ..at(d, runs.path(), "r2")
        };
        let s = step::start(&asked).unwrap();
        assert_eq!(s["done"], json!(true), "{s}");
        assert_eq!(disposition(&asked.run_dir, 'Y'), json!(left));
    }
}

/// The whole list of a launcher whose one record is a rule of the text `body`.
fn rule(body: &str) -> Value {
    json!([{"id": "rule-0123456789", "kind": "rule", "title": "f may return any constant",
        "body": body, "scope": "src", "status": "active"}])
}

/// A whole list that holds the rule keeps the cover its judge gave while the rule stands as it was
/// judged; one that holds it reworded lets the cover go, and the judge is asked again.
#[test]
fn a_whole_list_keeps_a_cover_unasked_while_it_holds_the_rule_as_judged() {
    const JUDGED: &str = "callers ignore it";
    const REWORDED: &str = "callers ignore it, but only in tests";
    let elsewhere: Change = |d| {
        commit(d, "src/other.rs", "pub fn g() -> u8 { 0 }\n");
    };
    let changes: [(&str, Change); 3] = [
        ("a rebase", rebase),
        ("an inert fix", inert),
        ("a fix elsewhere", elsewhere),
    ];
    let bodies = [(JUDGED, false), (REWORDED, true)];
    for ((what, change), (body, again)) in changes
        .into_iter()
        .flat_map(|c| bodies.into_iter().map(move |b| (c, b)))
    {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let d = repo.path();
        let asked = |name: &str, body: &str| StartOptions {
            prior_decisions: Some(Ok(rule(body))),
            ..at(d, runs.path(), name)
        };
        let judged = |asked: &StartOptions, found: &[Value]| {
            let s = step::start(asked).unwrap();
            let (_, seen) = remembered::drive(&asked.run_dir, s, found, &Value::Null);
            let left = disposition(&asked.run_dir, 'Y');
            assert_eq!(left, json!("covered"), "{what}: {body}");
            seen.ids.iter().any(|id| id == "rule-judge")
        };
        let found = [titled("Medium", 1, "Y: f returns 1, not 0")];
        assert!(judged(&asked("r1", JUDGED), &found), "round 1");
        change(d);
        assert_eq!(judged(&asked("r2", body), &[]), again, "{what}: {body}");
    }
}
