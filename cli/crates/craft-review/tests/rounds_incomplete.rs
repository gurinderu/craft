//! A round that ends INCOMPLETE — stopped by its driver or on the usage limit — leaves the round
//! link the branch's next round builds on, which reads again from where it started (realm
//! @nick/craft, node #982).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rounds::{adjudicators, at, commit, drive, found, link_of, repo, report, round_one};
use common::{assert_contains_all, ids, lens, prompt_of, scout, submit};
use craft_review::step::{self, Said, StartOptions};
use serde_json::{Value, json};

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
        (
            &link["version"],
            &link["round"],
            &link["incomplete"],
            &link["from"]
        ),
        (&json!(2), &json!(2), &json!(true), &json!(r1)),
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

/// The titles in the ledger of the round link the run in `run` left.
fn titles(run: &Path) -> Vec<String> {
    link_of(run)["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap().to_owned())
        .collect()
}

/// Round 1 in `<runs>/r1`, answered until its verifiers are handed out: its lenses found X.
fn to_verification(repo: &Path, runs: &Path) -> std::path::PathBuf {
    let r1 = runs.join("r1");
    let mut s = step::start(&at(repo, runs, "r1")).unwrap();
    let first = [found("High", "RS-X", "X: f returns 1")];
    while !ids(&s).iter().any(|id| id.starts_with("verify-")) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else {
                let rest = id.strip_prefix("lens-rust-").unwrap();
                let mine = rest.starts_with("errors");
                lens(
                    rest.split('-').next().unwrap(),
                    if mine { &first } else { &[] },
                )
            };
            answers.insert(id, a);
        }
        s = submit(&r1, Value::Object(answers));
    }
    r1
}

/// A round stopped on the limit while its findings wait for their verifiers leaves them in its
/// link, as its INCOMPLETE report shows them, not only the priors it came in with.
#[test]
fn a_round_stopped_in_verification_keeps_its_own_findings_in_its_link() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = to_verification(repo.path(), runs.path());
    let said = Said {
        limit: Some("You've hit your limit"),
        ..Said::default()
    };
    let s = step::submit_with(&r1, None, &said).unwrap();
    assert_eq!(s["stopped"]["cause"], json!("limit"));
    assert_eq!(titles(&r1), ["X: f returns 1"]);
}

/// The same when its driver stops it there.
#[test]
fn a_round_its_driver_stopped_in_verification_keeps_its_own_findings_in_its_link() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = to_verification(repo.path(), runs.path());
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r1, &["stopped"], &w);
    assert_eq!(titles(&r1), ["X: f returns 1"]);
}

/// The commit a `HEAD`-relative ref names.
fn rev(repo: &Path, spec: &str) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", spec])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A delta first round stopped by its driver records where its lenses started — the merge-base
/// it read from when it started — not its base ref resolved again after `HEAD` moved on.
#[test]
fn an_incomplete_delta_round_records_where_it_started_not_where_its_ref_points_now() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 0 }\n");
    let started = rev(repo.path(), "HEAD~1");
    let r1 = runs.path().join("r1");
    step::start(&StartOptions {
        base: Some("HEAD~1".into()),
        delta: true,
        ..at(repo.path(), runs.path(), "r1")
    })
    .unwrap();
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 1 }\n");
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r1, &["stopped"], &w);
    assert_eq!(link_of(&r1)["from"], json!(started));
}

/// A run that files no telemetry still says its round link could not be left.
#[test]
fn a_link_that_cannot_be_left_is_said_with_no_record_to_file() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    std::fs::create_dir(r1.join("round.json")).unwrap();
    let w = craft_review::filing::StoreWriter::default();
    let lost = craft_review::filing::unfinished(&r1, &["stopped"], &w).unwrap();
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert!(
        lost[0].starts_with("the round link of this run was not left: "),
        "{lost:?}"
    );
}

/// A finished round's link stands: a stop filed after it leaves no incomplete one over it.
#[test]
fn a_finished_rounds_link_is_never_replaced_by_an_incomplete_one() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    let r1 = runs.path().join("r1");
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r1, &["stopped"], &w);
    let link = link_of(&r1);
    assert_eq!(link.get("incomplete"), None, "{link}");
    assert_eq!(
        link["version"],
        json!(1),
        "a finished link stays in the format every binary reads"
    );
    assert_eq!(titles(&r1).len(), 3, "{link}");
}

/// An incomplete round whose start is no longer on the branch's history (a rebase) leaves the next
/// round nothing to start from but the branch's base: it reads the whole diff again.
#[test]
fn a_round_after_an_incomplete_one_whose_start_left_the_history_reads_it_whole() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let r2 = runs.path().join("r2");
    step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r2, &["stopped"], &w);
    let mut link = link_of(&r2);
    assert_eq!(link["from"], json!(r1));
    link["from"] = json!("0123456789abcdef0123456789abcdef01234567");
    std::fs::write(r2.join("round.json"), link.to_string()).unwrap();
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_contains_all(
        &prompt_of(&s["tasks"][0]),
        &["git diff --stat 'origin/main'...HEAD"],
    );
}
