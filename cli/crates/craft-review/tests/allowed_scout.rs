//! The scout under the reviewer's allowed lenses (realm @nick/craft, node #844): told to pick no
//! more than the list holds and the safety lens only when listed, and not asked at all of a part
//! the list names no lens of; a list that could not be read allows nothing.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::allowed::{notes, start, state};
use common::{fixture, ids, prompt_of};
use craft_review::step::StartOptions;
use serde_json::{Value, json};

fn scout_prompt(listed: &[&str]) -> String {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (_, s) = start(repo.path(), out.path(), Some(listed), |o| o);
    assert_eq!(ids(&s), ["scout-rust"]);
    prompt_of(s.get("tasks").and_then(|t| t.get(0)).unwrap())
}

#[test]
fn the_scout_is_told_the_lists_minimum_and_the_safety_lens_only_when_listed() {
    let one = scout_prompt(&["rust:tests"]);
    assert!(
        one.contains("(minimum 1; always include the dominant category)."),
        "{one}"
    );
    assert!(!one.contains("include 'safety'"), "{one}");

    let three = scout_prompt(&["rust:tests", "rust:errors", "rust:safety"]);
    assert!(
        three.contains("(minimum 2; always include the dominant category, and include 'safety' unless the diff clearly touches nothing related to"),
        "{three}"
    );

    let two = scout_prompt(&["rust:tests", "rust:errors"]);
    assert!(
        two.contains("(minimum 2; always include the dominant category)."),
        "{two}"
    );
}

/// A run's start over a part the list leaves with no lens: done at once, at Warning, the part named
/// unread and no scout asked or said missing.
fn done_unread(s: &Value) -> String {
    assert_eq!(s["done"], json!(true), "no scout is asked: {s}");
    assert_eq!(s["verdict"], json!("Warning"), "{s}");
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains("rust part the reviewer's allowed list left with no lens")
            && report.contains("NOT reviewed by any lens: src/lib.rs")
            && !report.contains("scout classification"),
        "{report}"
    );
    report
}

#[test]
fn a_part_the_list_names_no_lens_of_gets_no_scout() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (_, s) = start(
        repo.path(),
        out.path(),
        Some(&["general:correctness"]),
        |o| o,
    );
    done_unread(&s);
}

#[test]
fn a_list_that_could_not_be_read_allows_nothing_and_is_said() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (run, s) = start(repo.path(), out.path(), None, |o| StartOptions {
        allowed_unread: "review.toml: [allowed]: bad".into(),
        ..o
    });
    done_unread(&s);
    let said = notes(&state(&run));
    assert!(
        said.contains(
            "[allowed] section could not be read (review.toml: [allowed]: bad): it allows nothing"
        ),
        "{said}"
    );
}
