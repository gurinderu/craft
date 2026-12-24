//! When a round settles the findings a project rule covered in the round before: only by the records
//! it is to know, those of a recall that was due or of a list said to be the launcher's whole one;
//! with neither, each cover stands (realm @nick/craft, node #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::moved::rebased_over;
use common::rounds::{adjudicators, at, commit, covered, drive, link_of, repo, reviewed};
use common::{git, ids};
use craft_review::state::{self, RunState, TaskKind, TaskState};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// What stands between the two rounds.
type Change = fn(&Path);
/// What is made of the second round's state once it has started.
type Edit = fn(&mut RunState);

/// The round after one that left `X` open and `Y` covered by a rule, `change` made between them,
/// asked to recall or not (`recall`) and given `records`: started, its state then edited by `edit`,
/// and driven to its end, its recall finding no record. How the covered finding was left, and
/// whether a recall was due.
fn cover_left(
    change: &dyn Fn(&Path),
    (recall, records): (bool, Option<Value>),
    edit: &dyn Fn(&mut RunState),
) -> (Value, bool) {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    reviewed(d, runs.path(), &|row| {
        if row["title"].as_str().unwrap().starts_with('Y') {
            covered(row);
        }
    });
    change(d);
    let asked = StartOptions {
        recall,
        prior_decisions: records.map(Ok),
        ..at(d, runs.path(), "r2")
    };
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

/// The pending tasks of `run`, by id.
fn pending(run: &RunState) -> Value {
    let pending = run.tasks.iter().filter(|t| t.state == TaskState::Pending);
    pending.map(|t| json!({"id": t.id})).collect()
}

/// How the link of the run in `run` holds the finding whose title starts with `title`.
fn disposition(run: &Path, title: char) -> Value {
    let link = link_of(run);
    let rows = link["ledger"].as_array().unwrap();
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

/// A record that is not the rule: a rejection read from a pull request's thread.
fn another() -> Value {
    json!([{"kind": "decision", "title": "g is unnamed", "scope": "src/other.rs", "body": "b",
            "date": "2026-05-01", "author": "a", "links": []}])
}

/// A round that ends before its scouts recalls nothing, whatever ended it: a cover beside an open
/// finding stands, also when records were passed to add to the recall. A list said to be the whole
/// recall settles it.
#[test]
fn a_round_no_recall_was_due_in_settles_a_cover_only_by_a_whole_list() {
    let changes: [(&str, Change); 2] = [("a rebase", rebase), ("an inert fix", inert)];
    let mut wrong = Vec::new();
    for (what, change) in changes {
        for (recall, records, left) in [
            (true, None, "covered"),
            (true, Some(another()), "covered"),
            (false, None, "covered"),
            (false, Some(another()), "open"),
            (false, Some(json!([])), "open"),
        ] {
            let case = format!("{what}, recall: {recall}, given: {records:?}");
            let got = cover_left(&change, (recall, records), &|_| ());
            if got != (json!(left), false) {
                wrong.push((case, got));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A round that goes on to its lenses with no recall of its own knows only a list it is given.
#[test]
fn a_round_told_not_to_recall_settles_a_cover_only_by_its_list() {
    for (records, left) in [(None, "covered"), (Some(another()), "open")] {
        let got = cover_left(&fix, (false, records), &|_| ());
        assert_eq!(got, (json!(left), false));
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
        let got = cover_left(&fix, (true, None), &edit);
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
