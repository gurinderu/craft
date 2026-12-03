//! A repository's own reviewer that dies beside a lens round (realm @nick/craft, node #844): one the
//! run itself named is what its review needed, under a list or `--all-lenses` as without one — the
//! run is INCOMPLETE; one only the reviewer's allowed list added is a coverage gap holding the
//! verdict at Warning, said with what its agent last wrote. Without a list no last words are said.
#![expect(
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};

use common::allowed::{declare, died, finish, start};
use common::{fixture, ids, lens, scout, submit};
use craft_review::step::StartOptions;
use serde_json::{Map, Value, json};

const WROTE: &str = "boom: the agent crashed";

/// A run over a Rust change in a project declaring `reviewer` and `other`, under `listed` (none: no
/// list), the run naming `named`, widened when `all`: its directory and the step after the scout.
fn run(
    out: &Path,
    listed: Option<&[&str]>,
    named: Option<&str>,
    all: bool,
) -> (tempfile::TempDir, PathBuf, Value) {
    let repo = fixture(true);
    declare(repo.path(), "reviewer");
    declare(repo.path(), "other");
    let session = repo.path().to_path_buf();
    let (run, _) = start(repo.path(), out, listed, |o| StartOptions {
        session: Some(session),
        extra_lenses: named.map(str::to_owned),
        all_lenses: all,
        ..o
    });
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    (repo, run, s)
}

/// Submits, every task answered but `dead`, which dies saying [`WROTE`], until it is no longer
/// asked for: the step then.
fn kill(run: &Path, mut s: Value, dead: &str) -> Value {
    assert!(ids(&s).iter().any(|id| id == dead), "{s}");
    while s["done"] == json!(false) && ids(&s).iter().any(|id| id == dead) {
        let given: Map<String, Value> = ids(&s)
            .into_iter()
            .filter(|id| id != dead)
            .map(|id| (id, lens("x", &[])))
            .collect();
        s = died(run, &Value::Object(given), &[&format!("{dead}={WROTE}")]);
        assert!(s.get("stopped").is_none(), "{s}");
    }
    s
}

#[test]
fn a_reviewer_the_run_named_that_dies_under_a_list_leaves_the_run_incomplete() {
    for all in [false, true] {
        let out = tempfile::tempdir().unwrap();
        let listed: &[&str] = &["rust:errors", "extra:reviewer"];
        let (_repo, run, s) = run(out.path(), Some(listed), Some("reviewer"), all);
        let s = kill(&run, s, "extra-0-reviewer");
        let (done, report) = finish(&run, s);
        assert!(
            done["verdict"].as_str().unwrap().starts_with("INCOMPLETE"),
            "all: {all}: {done}"
        );
        assert!(
            report.contains("extra lens reviewer -- returned nothing")
                && !report.contains("it last wrote"),
            "all: {all}: {report}"
        );
    }
}

/// A run saved before the run's own reviewers were kept apart (no `asked` in its state), resumed on
/// this binary: a listed reviewer the run named that dies is still what its review needed.
#[test]
fn a_run_saved_without_the_reviewers_it_named_reads_a_listed_one_that_dies_as_needed() {
    for all in [false, true] {
        let out = tempfile::tempdir().unwrap();
        let listed: &[&str] = &["rust:errors", "extra:reviewer"];
        let (_repo, run, s) = run(out.path(), Some(listed), Some("reviewer"), all);
        let path = run.join("state.json");
        let mut state: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let extra = state["extra"].as_object_mut().unwrap();
        assert!(extra.remove("asked").is_some(), "{extra:?}");
        std::fs::write(&path, state.to_string()).unwrap();
        let s = kill(&run, s, "extra-0-reviewer");
        let (done, report) = finish(&run, s);
        assert!(
            done["verdict"].as_str().unwrap().starts_with("INCOMPLETE"),
            "all: {all}: {done}"
        );
        assert!(
            report.contains("extra lens reviewer -- returned nothing"),
            "all: {all}: {report}"
        );
    }
}

#[test]
fn a_reviewer_only_the_list_added_that_dies_beside_a_lens_round_is_a_gap_with_its_last_words() {
    for (named, dead) in [
        (None, "extra-0-reviewer"),
        (Some("other"), "extra-1-reviewer"),
    ] {
        let out = tempfile::tempdir().unwrap();
        let listed: &[&str] = &["rust:errors", "extra:reviewer"];
        let (_repo, run, s) = run(out.path(), Some(listed), named, named.is_some());
        let s = kill(&run, s, dead);
        let (done, report) = finish(&run, s);
        assert_eq!(done["verdict"], json!("Warning"), "{done}");
        assert!(
            report.contains(
                "extra lens reviewer the reviewer's allowed list names — returned nothing"
            ) && report.contains(&format!("it last wrote `{WROTE}`")),
            "{report}"
        );
    }
}

#[test]
fn without_a_list_a_named_reviewer_that_dies_is_said_without_its_last_words() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = run(out.path(), None, Some("reviewer"), false);
    let s = kill(&run, s, "extra-0-reviewer");
    let (done, report) = finish(&run, s);
    assert!(
        done["verdict"].as_str().unwrap().starts_with("INCOMPLETE"),
        "{done}"
    );
    assert!(
        report.contains("extra lens reviewer -- returned nothing")
            && !report.contains("last wrote"),
        "{report}"
    );
}
