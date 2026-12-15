//! A caught finding is not lost between a branch's rounds (realm @nick/craft, node #982): a `fresh`
//! delta from a round's head continues that round's chain; a `fresh` run that starts its own names
//! the open findings it leaves behind; a delta names the earlier findings outside its diff; and a
//! round that ends INCOMPLETE leaves the link the next round builds on.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::{assert_contains_all, git, ids, lens, prompt_of, scout, submit, titled};
use craft_review::step::{self, Said, StartOptions};
use serde_json::{Value, json};

/// A repository whose `origin/main` holds `src/lib.rs` and `src/other.rs`, and whose branch fills
/// `src/lib.rs` after it: edits of files the base already held, so the design lens stays out.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/lib.rs"), "").unwrap();
    std::fs::write(d.join("src/other.rs"), "pub fn g() {}\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(d, &["commit", "-qam", "feat: add f, which never fails"]);
    dir
}

/// A commit changing `file` alone.
fn commit(repo: &Path, file: &str, text: &str) -> String {
    std::fs::write(repo.join(file), text).unwrap();
    git(repo, &["commit", "-qam", "fix"]);
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn at(repo: &Path, runs: &Path, name: &str) -> StartOptions {
    StartOptions {
        run_dir: runs.join(name),
        ..common::opts(repo, runs)
    }
}

/// A finding of rule `rule` at `src/lib.rs:1`.
fn found(severity: &str, rule: &str, title: &str) -> Value {
    let mut f = titled(severity, 1, title);
    f["ruleId"] = json!(rule);
    f
}

/// Answers every task until the run is done: round 1's errors lens reports `first`, every
/// verifier confirms, every adjudicator answers `still-open`.
fn drive(run: &Path, mut s: Value, first: &[Value]) -> Value {
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                let mine = rest.starts_with("errors") && rest.ends_with("-r1");
                lens(
                    rest.split('-').next().unwrap(),
                    if mine { first } else { &[] },
                )
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else if id.starts_with("adjudicate-") {
                json!({"status": "still-open", "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
            } else {
                assert!(id.starts_with("verify-"), "{id}");
                common::verdict(false)
            };
            answers.insert(id, a);
        }
        s = submit(run, Value::Object(answers));
    }
    s
}

/// How many of the step's tasks adjudicate a prior finding.
fn adjudicators(s: &Value) -> usize {
    ids(s)
        .iter()
        .filter(|id| id.starts_with("adjudicate-"))
        .count()
}

fn report(done: &Value) -> String {
    std::fs::read_to_string(done["report"].as_str().unwrap()).unwrap()
}

/// Round 1 in `<runs>/r1`: two open Highs in `src/lib.rs` and an Info no verifier checked; its
/// head.
fn round_one(repo: &Path, runs: &Path) -> String {
    let s = step::start(&at(repo, runs, "r1")).unwrap();
    let first = [
        found("High", "RS-X", "X: f returns 1"),
        found("High", "RS-Y", "Y: f has no error path"),
        found("Info", "RS-Z", "Z: f is unnamed"),
    ];
    let done = drive(&runs.join("r1"), s, &first);
    assert_eq!(done["verdict"], json!("Block"), "{}", done["notRun"]);
    done["head"].as_str().unwrap().to_owned()
}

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
    assert_contains_all(
        &report(&done),
        &[
            "`fresh` was asked, but this delta starts at round 1's head, so it continues that round's chain",
        ],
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

#[test]
fn a_round_that_ends_incomplete_is_the_one_the_next_round_builds_on() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let r2 = runs.path().join("r2");
    step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    // Its driver stops it before any answer came in.
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r2, &["stopped"], &w);
    let link: Value =
        serde_json::from_str(&std::fs::read_to_string(r2.join("round.json")).unwrap()).unwrap();
    assert_eq!(
        (&link["round"], &link["incomplete"], &link["from"]),
        (&json!(2), &json!(true), &json!(r1)),
        "{link}"
    );
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    // Both of round 1's findings are still judged, and the lenses read from round 1's head: what
    // round 2 never read is read again.
    assert_eq!(adjudicators(&s), 2, "{:?}", ids(&s));
    assert_contains_all(
        &prompt_of(&s["tasks"][0]),
        &[&format!("git diff --stat '{r1}'...HEAD")],
    );
    let done = drive(&runs.path().join("r3"), s, &[]);
    let rr = &done["reReview"];
    assert_eq!(
        (&done["round"], &rr["priorRound"], &rr["priorIncomplete"]),
        (&json!(3), &json!(2), &json!(true)),
        "{rr}"
    );
    assert_contains_all(&report(&done), &["round 2 ended INCOMPLETE"]);
}

fn link_of(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("round.json")).unwrap()).unwrap()
}

#[test]
fn a_round_stopped_on_the_limit_leaves_an_incomplete_link_its_finish_replaces() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    submit(&r1, json!({"scout-rust": scout("small", &["errors"])}));
    let said = Said {
        limit: Some("You've hit your limit"),
        ..Said::default()
    };
    let s = step::submit_with(&r1, None, &said).unwrap();
    assert_eq!(s["stopped"]["cause"], json!("limit"));
    let link = link_of(&r1);
    assert_eq!(
        (&link["round"], &link["incomplete"], link.get("from")),
        (&json!(1), &json!(true), None),
        "a first round read the whole branch: {link}"
    );
    // Resumed and finished, its own link is a finished round's.
    let done = drive(&r1, step::submit(&r1, None).unwrap(), &[]);
    assert_eq!(done["done"], json!(true));
    assert_eq!(link_of(&r1).get("incomplete"), None);
}

#[test]
fn a_round_after_an_incomplete_one_over_the_whole_branch_reads_it_whole_again() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    submit(&r1, json!({"scout-rust": scout("small", &["errors"])}));
    let said = Said {
        limit: Some("You've hit your limit"),
        ..Said::default()
    };
    step::submit_with(&r1, None, &said).unwrap();
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    assert_contains_all(
        &prompt_of(&s["tasks"][0]),
        &["git diff --stat 'origin/main'...HEAD"],
    );
    let done = drive(&runs.path().join("r2"), s, &[]);
    assert_eq!(
        (&done["round"], &done["reReview"]["scope"]),
        (&json!(2), &json!("rescan"))
    );
    assert_contains_all(
        &report(&done),
        &[
            "the prior round ended INCOMPLETE over the whole branch, so the whole diff is read again",
        ],
    );
}
