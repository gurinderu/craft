//! A branch reviewed round by round, for the tests of what one round leaves the next (realm
//! @nick/craft, node #982).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;

use super::{git, ids, lens, scout, submit, titled};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// A repository whose `origin/main` holds `src/lib.rs` and `src/other.rs`, and whose branch fills
/// `src/lib.rs` after it: edits of files the base already held, so the design lens stays out.
pub fn repo() -> tempfile::TempDir {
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
pub fn commit(repo: &Path, file: &str, text: &str) -> String {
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

pub fn at(repo: &Path, runs: &Path, name: &str) -> StartOptions {
    StartOptions {
        run_dir: runs.join(name),
        ..super::opts(repo, runs)
    }
}

/// A finding of rule `rule` at `src/lib.rs:1`.
pub fn found(severity: &str, rule: &str, title: &str) -> Value {
    let mut f = titled(severity, 1, title);
    f["ruleId"] = json!(rule);
    f
}

/// Answers every task until the run is done: round 1's errors lens reports `first`, every
/// verifier confirms, every adjudicator answers `still-open`.
pub fn drive(run: &Path, s: Value, first: &[Value]) -> Value {
    judged(run, s, first, false)
}

/// [`drive`], or, with `cleared`, every verifier refuting, every adjudicator answering `resolved`
/// and no red team breaking it: the run leaves nothing open. A batch of findings is one finding.
pub fn judged(run: &Path, mut s: Value, first: &[Value], cleared: bool) -> Value {
    let status = if cleared { "resolved" } else { "still-open" };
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
            } else if id.starts_with("extra-") {
                lens("x", &[])
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else if id == "memory-recall" {
                super::remembered::nothing()
            } else if id.starts_with("critic-") {
                json!({"missingLenses": [], "notes": "coverage complete"})
            } else if let Some(a) = of_priors(&id, status) {
                a
            } else if id.starts_with("red-team-") {
                json!({"defeated": false, "attack": ""})
            } else if id.starts_with("verify-batch-") {
                let mut one = super::verdict(cleared);
                one["index"] = json!(0);
                json!({"verdicts": [one]})
            } else {
                assert!(id.starts_with("verify-"), "{id}");
                super::verdict(cleared)
            };
            answers.insert(id, a);
        }
        s = submit(run, Value::Object(answers));
    }
    s
}

/// The answer to `id` when it is about the prior round's findings: each adjudicator says `status`,
/// and the agent asked which the fixes touched names none, so each keeps its adjudicator.
fn of_priors(id: &str, status: &str) -> Option<Value> {
    if id == "touched" {
        return Some(json!({"findings": []}));
    }
    id.starts_with("adjudicate-").then(
        || json!({"status": status, "currentLine": 1, "note": "", "invariant": "i", "attack": ""}),
    )
}

/// How many of the step's tasks adjudicate a prior finding.
pub fn adjudicators(s: &Value) -> usize {
    ids(s)
        .iter()
        .filter(|id| id.starts_with("adjudicate-"))
        .count()
}

pub fn report(done: &Value) -> String {
    std::fs::read_to_string(done["report"].as_str().unwrap()).unwrap()
}

/// Round 1 in `<runs>/r1`: two open Highs in `src/lib.rs` and an Info no verifier checked; its
/// head.
pub fn round_one(repo: &Path, runs: &Path) -> String {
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

/// The round link the run in `run` left.
pub fn link_of(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("round.json")).unwrap()).unwrap()
}

/// [`round_one`], its findings then rewritten in its link by `edit`; its head.
pub fn reviewed(repo: &Path, runs: &Path, edit: &dyn Fn(&mut Value)) -> String {
    let head = round_one(repo, runs);
    let mut link = link_of(&runs.join("r1"));
    for row in link["ledger"].as_array_mut().unwrap() {
        edit(row);
    }
    std::fs::write(runs.join("r1/round.json"), link.to_string()).unwrap();
    head
}

/// Makes `row` a finding of `src/other.rs` a project rule covered.
pub fn covered(row: &mut Value) {
    row["disposition"] = json!("covered");
    row["file"] = json!("src/other.rs");
    row["coveredBy"] = json!("rule-1");
    row["ruleBasis"] = json!("digest");
}

/// Runs `asked` as a finished round whose lenses found nothing.
pub fn clean_round(asked: &StartOptions) -> Value {
    let done = drive(&asked.run_dir, step::start(asked).unwrap(), &[]);
    assert_eq!(done["done"], json!(true), "{done}");
    done
}

/// Asserts `s` is a finished step that handed out no task.
#[track_caller]
pub fn ended_at_once(s: &Value) {
    assert_eq!(s["done"], json!(true), "{s}");
    assert!(s.get("tasks").is_none(), "{s}");
    assert_eq!(s["lensRounds"], json!([]), "{s}");
}

/// Starts `asked`, a round nothing changed before, and asserts it reads the whole diff again and
/// says it does because of `why`; its first step.
#[track_caller]
pub fn read_again(asked: &StartOptions, why: &str) -> Value {
    let s = step::start(asked).unwrap();
    let state = std::fs::read_to_string(asked.run_dir.join("state.json")).unwrap();
    let state: Value = serde_json::from_str(&state).unwrap();
    assert_eq!(s["done"], json!(false), "{why}: {s}");
    assert_eq!(state["context"]["reReview"], json!("rescan"), "{why}");
    assert_eq!(state["chain"].get("unchanged"), None, "{why}");
    let said = state["chain"]["rescan"].as_str().unwrap();
    assert!(said.contains(why), "{why}: {said}");
    s
}
