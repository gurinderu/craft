//! Under unit mode each slice of a lens is a dispatch of its own: after an INCOMPLETE round only the
//! slice that was lost reads its whole range again (realm @nick/craft, node #1058).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rounds::at;
use common::workspace::{body, workspace};
use common::{git, ids, lens, prompt_of, scout, submit};
use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

fn asked(repo: &Path, runs: &Path, name: &str) -> StartOptions {
    StartOptions {
        unit_scope: true,
        ..at(repo, runs, name)
    }
}

/// The step of `asked` after its scout.
fn sent(asked: &StartOptions) -> Value {
    let s = step::start(asked).unwrap();
    let answers: Map<String, Value> = ids(&s)
        .into_iter()
        .map(|id| (id, scout("small", &["errors"])))
        .collect();
    submit(&asked.run_dir, Value::Object(answers))
}

/// Drives `asked` from `s` to its end but for the tasks `lost`, each errors lens leaving the
/// `questions`.
fn drive(asked: &StartOptions, mut s: Value, lost: &[&str], questions: &Value) -> Value {
    while s["done"] == json!(false) {
        let answers: Map<String, Value> = ids(&s)
            .into_iter()
            .filter(|id| !lost.contains(&id.as_str()))
            .map(|id| {
                let mut a = lens("x", &[]);
                if id.starts_with("critic-") {
                    a = json!({"missingLenses": [], "notes": "coverage complete"});
                } else if id.starts_with("seam-") {
                    a = json!({"answered": 0, "findings": [], "dispositions": []});
                } else if id.contains("-errors-r1-s") {
                    a["questions"] = questions.clone();
                }
                (id, a)
            })
            .collect();
        s = submit(&asked.run_dir, Value::Object(answers));
    }
    s
}

/// The planned lenses `s` sends that may be narrowed: the contracts, one a unit, and the security
/// lenses run whole in every round.
fn planned(s: &Value) -> Vec<String> {
    let all = ids(s).into_iter();
    let whole = ["-contract-", "-security-", "-safety-"];
    all.filter(|id| !whole.iter().any(|w| id.contains(w)))
        .collect()
}

#[test]
fn only_the_lost_slice_of_a_lens_reads_its_whole_range() {
    let (repo, runs) = (workspace(7, 120), tempfile::tempdir().unwrap());
    let r1 = asked(repo.path(), runs.path(), "r1");
    let first = sent(&r1);
    let all = planned(&first);
    let done = drive(&r1, first, &["lens-rust-errors-r1-s1"], &json!([]));
    assert_eq!(done["verdict"], json!("INCOMPLETE"), "{done}");

    // Nothing new: that slice alone.
    let s = sent(&asked(repo.path(), runs.path(), "r2"));
    assert_eq!(planned(&s), ["lens-rust-errors-r1-s1"]);

    // A file of the other crate changed: its slices read that file, every whole-diff lens too.
    std::fs::write(repo.path().join("crates/a/src/f0.rs"), body(121)).unwrap();
    git(repo.path(), &["commit", "-qam", "fix: f0"]);
    let s = sent(&asked(repo.path(), runs.path(), "r3"));
    let got = planned(&s);
    let want = |id: &&String| !id.ends_with("-s1") || *id == "lens-rust-errors-r1-s1";
    assert_eq!(got, all.iter().filter(want).cloned().collect::<Vec<_>>());
    for t in s["tasks"].as_array().unwrap() {
        let (id, p) = (t["id"].as_str().unwrap(), prompt_of(t));
        if id == "lens-rust-errors-r1-s1" {
            assert!(p.contains("':(literal)crates/b/src/f6.rs'"), "{p}");
        } else if id == "lens-rust-errors-r1-s0" {
            assert!(p.contains("':(literal)crates/a/src/f0.rs'"), "{p}");
            assert!(!p.contains("crates/a/src/f1.rs"), "{p}");
        }
    }
}

/// A file its slice no longer holds is shown to that slice's lens all the same.
#[test]
fn a_file_deleted_from_a_slice_is_shown_to_the_lens_that_read_it() {
    let (repo, runs) = (workspace(7, 120), tempfile::tempdir().unwrap());
    let r1 = asked(repo.path(), runs.path(), "r1");
    let first = sent(&r1);
    drive(&r1, first, &["lens-rust-errors-r1-s1"], &json!([]));
    git(repo.path(), &["rm", "-q", "crates/a/src/f0.rs"]);
    git(repo.path(), &["commit", "-qm", "fix: drop f0"]);
    let s = sent(&asked(repo.path(), runs.path(), "r2"));
    let tasks = s["tasks"].as_array().unwrap();
    let mut mine = tasks
        .iter()
        .filter(|t| t["id"] == json!("lens-rust-errors-r1-s0"));
    let p = prompt_of(mine.next().unwrap());
    assert!(p.contains("':(literal)crates/a/src/f0.rs'"), "{p}");
    assert!(!p.contains("crates/a/src/f1.rs"), "{p}");
}

/// The questions its lenses left a coordinator that never answered are in no link: they ask again.
#[test]
fn a_lost_coordinator_of_open_questions_sends_every_lens_again() {
    let question = json!([{"unit": "crates/a", "symbol": "f0", "path": "crates/a/src/f0.rs", "ask": "does f0 close it?",
           "findingTitle": "t", "findingFile": "crates/b/src/f0.rs", "blocking": false, "answered": false, "answer": ""}]);
    for (questions, again) in [(question, true), (json!([]), false)] {
        let (repo, runs) = (workspace(7, 120), tempfile::tempdir().unwrap());
        let r1 = asked(repo.path(), runs.path(), "r1");
        let first = sent(&r1);
        let all = planned(&first);
        let done = drive(&r1, first, &["seam-rust"], &questions);
        assert_eq!(done["verdict"], json!("INCOMPLETE"), "{done}");
        let s = sent(&asked(repo.path(), runs.path(), "r2"));
        assert_eq!(
            planned(&s),
            if again { all } else { Vec::new() },
            "{questions}"
        );
    }
}
