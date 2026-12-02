//! The reviewer's allowed lenses under unit mode (realm @nick/craft, node #844): the contract lens
//! of each unit runs only when the list names it (`rust:contract`), `--all-lenses` runs it and names
//! it among what the list would have cut, and no seam coordinator judges a part the list left with
//! no lens.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::allowed::start;
use common::workspace::workspace;
use common::{ids, lens, scout, submit, verdict};
use craft_review::step::StartOptions;
use serde_json::{Map, Value, json};

fn unit(o: StartOptions) -> StartOptions {
    StartOptions {
        unit_scope: true,
        ..o
    }
}

/// Every pending task of `s` answered with nothing.
fn nothing(s: &Value) -> Value {
    let all: Map<String, Value> = ids(s)
        .into_iter()
        .map(|id| {
            let a = if id.starts_with("dedup-") {
                json!({"groups": []})
            } else if id.starts_with("verify-") {
                verdict(false)
            } else if id.starts_with("seam-") {
                json!({"answered": 0, "findings": [], "dispositions": []})
            } else {
                lens("x", &[])
            };
            (id, a)
        })
        .collect();
    Value::Object(all)
}

/// The run's tasks to its end, each step's ids kept: the finished step and every id handed out.
fn to_the_end(run: &std::path::Path, mut s: Value) -> (Value, Vec<String>) {
    let mut seen = Vec::new();
    while s.get("done") == Some(&json!(false)) {
        seen.extend(ids(&s));
        s = submit(run, nothing(&s));
    }
    (s, seen)
}

fn report(s: &Value) -> String {
    std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap()
}

fn contracts(s: &Value) -> Vec<String> {
    ids(s)
        .into_iter()
        .filter(|id| id.contains("-contract-"))
        .collect()
}

#[test]
fn the_contract_lens_runs_only_when_the_list_names_it() {
    let repo = workspace(7, 120);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = start(repo.path(), out.path(), Some(&["rust:errors"]), unit);
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert!(contracts(&s).is_empty(), "{:?}", ids(&s));
    let (done, _) = to_the_end(&run, s);
    assert!(
        report(&done).contains("Cut by the reviewer's allowed list: "),
        "{}",
        report(&done)
    );
    let line = report(&done)
        .lines()
        .find(|l| l.starts_with("Cut by the reviewer's allowed list"))
        .unwrap()
        .to_owned();
    assert!(line.contains("contract"), "{line}");

    let (repo, out) = (workspace(7, 120), tempfile::tempdir().unwrap());
    let listed: &[&str] = &["rust:errors", "rust:contract"];
    let (run, _) = start(repo.path(), out.path(), Some(listed), unit);
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(
        contracts(&s),
        ["lens-rust-contract-r1-u0", "lens-rust-contract-r1-u1"]
    );
}

#[test]
fn all_lenses_runs_the_contract_lens_and_names_it_as_the_list_would_cut_it() {
    let repo = workspace(7, 120);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = start(repo.path(), out.path(), Some(&["rust:errors"]), |o| {
        StartOptions {
            all_lenses: true,
            ..unit(o)
        }
    });
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(contracts(&s).len(), 2, "{:?}", ids(&s));
    let (done, _) = to_the_end(&run, s);
    let line = report(&done)
        .lines()
        .find(|l| l.starts_with("Run by `--all-lenses`"))
        .unwrap_or_default()
        .to_owned();
    assert!(line.contains("contract"), "{}", report(&done));
}

#[test]
fn no_seam_coordinator_judges_a_part_the_list_left_with_no_lens() {
    let repo = workspace(7, 120);
    let out = tempfile::tempdir().unwrap();
    let (run, s) = start(
        repo.path(),
        out.path(),
        Some(&["general:correctness"]),
        unit,
    );
    let s = if s["done"] == json!(false) {
        submit(&run, json!({"scout-rust": scout("small", &["errors"])}))
    } else {
        s
    };
    let (done, seen) = to_the_end(&run, s);
    assert!(!seen.iter().any(|id| id.starts_with("seam-")), "{seen:?}");
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
}
