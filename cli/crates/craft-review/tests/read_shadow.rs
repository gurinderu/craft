//! A round files what its lenses read in `round.json`, and a later round of the branch says what a
//! narrowing round would have skipped — and still runs every lens (realm @nick/craft, node #89).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::{fixture, ids, lens, opts, scout, submit};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// Why a read is kept when its lens was briefed otherwise.
const BRIEF: &str = "the lens's brief changed: craft's version or an input of its prompt";

/// What a round is asked: strict or not, and the intent its scout says.
#[derive(Clone, Copy)]
struct Asked<'a> {
    full_every: u32,
    strict: bool,
    intent: &'a str,
}

const PLAIN: Asked<'static> = Asked {
    full_every: 0,
    strict: false,
    intent: "add f, which never fails",
};

/// Answers every task until the run is done: a small plan picking `errors` for `intent`, no lens
/// finding; the lens tasks it ran, by id.
fn drive(run: &Path, mut s: Value, intent: &str) -> (Value, Vec<String>) {
    let mut lenses = Vec::new();
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if id.starts_with("scout-") {
                let mut a = scout("small", &["errors"]);
                a["intent"] = json!(intent);
                a
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else {
                lenses.push(id.clone());
                let name = id.strip_prefix("lens-rust-").unwrap();
                lens(name.split('-').next().unwrap(), &[])
            };
            answers.insert(id, a);
        }
        answered_by(run, answers.keys(), "m1");
        s = submit(run, Value::Object(answers));
    }
    (s, lenses)
}

/// Each of `ids` answered by OpenCode's default `model`, as a host driver writes it in the run's
/// task ledger.
fn answered_by<'a>(run: &Path, ids: impl Iterator<Item = &'a String>, model: &str) {
    let lines: Vec<craft_step::ledger::Line> = ids
        .map(|id| {
            serde_json::from_value(json!({"type": "attempt", "id": id, "label": id,
                "backend": "opencode", "tier": "opus", "hostVersion": "opencode v2.5.1",
                "defaultModel": model, "agent": "review-task", "body": "bare", "got": "answered"}))
            .unwrap()
        })
        .collect();
    craft_step::ledger::append(run, &lines).unwrap();
}

fn run(repo: &Path, runs: &Path, name: &str, full_every: u32) -> (Value, Vec<String>) {
    run_as(
        repo,
        runs,
        name,
        Asked {
            full_every,
            ..PLAIN
        },
    )
}

fn run_as(repo: &Path, runs: &Path, name: &str, asked: Asked<'_>) -> (Value, Vec<String>) {
    let dir = runs.join(name);
    let s = step::start(&StartOptions {
        run_dir: dir.clone(),
        full_every: asked.full_every,
        strict: asked.strict,
        ..opts(repo, runs)
    })
    .unwrap();
    drive(&dir, s, asked.intent)
}

/// Marks the round in `<runs>/<name>` as one that ended INCOMPLETE over the whole branch: a round
/// on its head after it reads the whole diff again, where a round with nothing changed since a
/// finished one runs no lens at all (realm @nick/craft, node #1054).
fn whole_again(runs: &Path, name: &str) {
    let mut link = round_json(runs, name);
    link["version"] = json!(2);
    link["incomplete"] = json!(true);
    let path = runs.join(name).join("round.json");
    std::fs::write(path, link.to_string()).unwrap();
}

/// The shadow of the second of two rounds on one head, the first finished, the second asked
/// `second`: the same ask again is made to read by [`whole_again`].
fn second_round(second: Asked<'_>) -> Value {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    run(repo.path(), runs.path(), "r1", 0);
    if !second.strict {
        whole_again(runs.path(), "r1");
    }
    let (done, _) = run_as(repo.path(), runs.path(), "r2", second);
    done["narrowedShadow"].clone()
}

/// Whether `shadow` would skip nothing and kept every read it compared for its brief alone.
fn kept_for_the_brief(shadow: &Value) -> bool {
    let kept = shadow["kept"].as_object().unwrap();
    shadow["pairs"] == 0
        && kept.len() == 1
        && kept.get(BRIEF).is_some_and(|n| n.as_u64() >= Some(2))
}

fn round_json(runs: &Path, name: &str) -> Value {
    let text = std::fs::read_to_string(runs.join(name).join("round.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn report(runs: &Path, name: &str) -> String {
    std::fs::read_to_string(runs.join(name).join("report.md")).unwrap()
}

#[test]
fn a_round_files_its_reads_with_their_blobs() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    run(repo.path(), runs.path(), "r1", 0);
    let read = &round_json(runs.path(), "r1")["read"];
    let entries = read["entries"].as_array().unwrap();
    let errors = entries.iter().find(|e| e["lens"] == "errors").unwrap();
    assert_eq!(errors["profile"], "rust");
    assert_eq!(errors["complete"], true, "{errors}");
    assert_eq!(errors["model"], "opus");
    assert_eq!(errors["files"][0]["path"], "src/lib.rs");
    let blob = errors["files"][0]["blob"].as_str().unwrap();
    assert_eq!(blob.len(), 40, "the blob at the head read: {errors}");
    assert_eq!(errors["brief"].as_str().unwrap().len(), 64);
    assert!(!read["head"].as_str().unwrap().is_empty());
    // Not a first-round record of the shadow: a first round chains onto nothing.
    assert!(report(runs.path(), "r1").find("Would narrow").is_none());
}

#[test]
fn a_lens_that_read_no_rubric_is_filed_as_an_incomplete_read() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let dir = runs.path().join("r1");
    let mut s = step::start(&StartOptions {
        run_dir: dir.clone(),
        ..opts(repo.path(), runs.path())
    })
    .unwrap();
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if id.starts_with("scout-") {
                scout("small", &["safety"])
            } else if id == "lens-rust-safety-r1" {
                json!({"lens": "safety", "findings": [], "setAside": [], "rubricRead": []})
            } else {
                let name = id.strip_prefix("lens-rust-").unwrap();
                lens(name.split('-').next().unwrap(), &[])
            };
            answers.insert(id, a);
        }
        s = submit(&dir, Value::Object(answers));
    }
    let read = &round_json(runs.path(), "r1")["read"];
    let complete = |lens: &str| {
        read["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["lens"] == lens)
            .unwrap()["complete"]
            .clone()
    };
    assert_eq!(
        (complete("safety"), complete("tests")),
        (json!(false), json!(true))
    );
}

#[test]
fn a_same_head_repeat_says_what_it_would_skip_and_runs_every_lens() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let (_, first) = run(repo.path(), runs.path(), "r1", 0);
    whole_again(runs.path(), "r1");
    // A re-review's framing differs from a first review's, and frames the same read.
    let (done, second) = run(repo.path(), runs.path(), "r2", 0);
    assert_eq!(first.len(), second.len(), "no lens skipped: {second:?}");
    let shadow = &done["narrowedShadow"];
    assert_eq!(shadow["priorRound"], 1, "{done}");
    let pairs = shadow["pairs"].as_u64().unwrap();
    assert!(pairs >= 2, "{shadow}");
    assert_eq!(
        shadow["reasons"]["same head as round 1, read completely there"],
        json!(pairs)
    );
    // No host priced the tasks: unknown, never zero.
    assert_eq!(shadow["savingUsd"], Value::Null, "{shadow}");
    assert!(
        shadow["savingUnknown"]
            .as_str()
            .unwrap()
            .contains("no price")
    );
    let text = report(runs.path(), "r2");
    assert!(text.contains("## Would narrow (shadow)"), "{text}");
    assert!(
        text.contains("- `rust:errors` — `src/lib.rs` — read in round 1 at `"),
        "{text}"
    );
    // Security is never narrowed.
    assert!(!text.contains("`rust:security`"), "{text}");
}

#[test]
fn a_strict_round_after_a_plain_one_on_the_same_head_keeps_every_read() {
    let shadow = second_round(Asked {
        strict: true,
        ..PLAIN
    });
    assert!(kept_for_the_brief(&shadow), "{shadow}");
}

#[test]
fn a_round_whose_scout_says_another_intent_still_narrows() {
    let plain = second_round(PLAIN);
    let shadow = second_round(Asked {
        intent: "add f, which may fail",
        ..PLAIN
    });
    assert!(shadow["pairs"].as_u64() >= Some(2), "{shadow}");
    assert_eq!(shadow["pairs"], plain["pairs"], "{shadow} against {plain}");
}

#[test]
fn a_prior_round_without_a_read_holds_the_shadow_full() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    run(repo.path(), runs.path(), "r1", 0);
    let path = runs.path().join("r1/round.json");
    let mut old = round_json(runs.path(), "r1");
    old.as_object_mut().unwrap().remove("read");
    std::fs::write(&path, old.to_string()).unwrap();
    whole_again(runs.path(), "r1");
    let (done, _) = run(repo.path(), runs.path(), "r2", 0);
    let shadow = &done["narrowedShadow"];
    assert_eq!(
        done["reReview"]["chained"], true,
        "an old record still chains: {done}"
    );
    assert_eq!(shadow["pairs"], 0, "{shadow}");
    assert!(
        shadow["held"][0]
            .as_str()
            .unwrap()
            .contains("filed no read ledger")
    );
}

#[test]
fn a_scheduled_rescan_stays_full() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    run(repo.path(), runs.path(), "r1", 2);
    // The period waits for a round with something new (realm @nick/craft, node #1054).
    std::fs::write(repo.path().join("src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    common::git(repo.path(), &["commit", "-qam", "fix: f"]);
    let (done, _) = run(repo.path(), runs.path(), "r2", 2);
    let shadow = &done["narrowedShadow"];
    assert_eq!(shadow["pairs"], 0, "{shadow}");
    assert!(
        shadow["held"][0].as_str().unwrap().contains("fullEvery"),
        "{shadow}"
    );
    assert!(report(runs.path(), "r2").contains("Nothing would narrow against round 1"));
}

#[test]
fn a_file_changed_since_the_prior_head_is_never_skipped() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    run(repo.path(), runs.path(), "r1", 0);
    std::fs::write(repo.path().join("src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    common::git(repo.path(), &["commit", "-qam", "fix: f"]);
    let (done, _) = run(repo.path(), runs.path(), "r2", 0);
    let shadow = &done["narrowedShadow"];
    assert_eq!(shadow["pairs"], 0, "{shadow}");
    let kept = shadow["kept"].as_object().unwrap();
    assert!(
        kept.contains_key("fix commits since the prior head"),
        "{shadow}"
    );
}
