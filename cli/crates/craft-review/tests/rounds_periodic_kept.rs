//! A re-read of the whole diff that is not the period keeps the depth asked: `fullEvery: 1`, an
//! explicit ask to read the whole diff every round, and a round after one that ended INCOMPLETE over
//! the whole branch (realm @nick/craft, node #1057).

mod common;

use common::periodic::{at, filed_depth, finish, fix, report, run, state};
use common::{fixture, scout, submit};
use craft_review::step::{self, Said, StartOptions};
use serde_json::json;

#[test]
fn a_whole_re_read_asked_for_every_round_keeps_the_full_depth_asked() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let asked = |name| StartOptions {
        full_every: 1,
        ..at(repo.path(), runs, name)
    };
    run(&asked("r1"));
    fix(repo.path(), 2);
    let (started, done) = run(&asked("r2"));
    assert_eq!(done["reReview"]["scope"], json!("rescan"));
    assert_eq!(started["light"], json!(false), "{started}");
    assert_eq!(done["reReview"].get("lightened"), None, "{done}");
    assert_eq!(filed_depth(&runs.join("r2")), "full");
    let why = done["reReview"]["rescan"].as_str().unwrap();
    assert!(
        why.contains("fullEvery=1") && !why.contains("light"),
        "{why}"
    );
    let text = report(&done);
    assert!(!text.contains("not the full depth asked"), "{text}");
    assert!(!text.contains("LIGHT pass"), "{text}");
}

#[test]
fn a_round_after_an_incomplete_one_over_the_whole_branch_keeps_the_depth_asked_on_the_period() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let r1 = runs.join("r1");
    step::start(&at(repo.path(), runs, "r1")).unwrap();
    submit(&r1, json!({"scout-rust": scout("small", &["errors"])}));
    let said = Said {
        limit: Some("You've hit your limit"),
        ..Said::default()
    };
    step::submit_with(&r1, None, &said).unwrap();
    fix(repo.path(), 2);
    // Round 2 of fullEvery=2 is also the period: the prior's unfinished read is why it reads whole.
    let r2 = StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, "r2")
    };
    let s = step::start(&r2).unwrap();
    let started = state(&r2.run_dir);
    let done = finish(&r2.run_dir, s);
    assert_eq!(done["reReview"]["scope"], json!("rescan"));
    assert_eq!(
        done["reReview"]["rescan"],
        json!(
            "the prior round ended INCOMPLETE over the whole branch, so the whole diff is read again"
        )
    );
    assert_eq!(started["light"], json!(false), "{started}");
    assert_eq!(done["reReview"].get("lightened"), None);
    assert_eq!(filed_depth(&runs.join("r2")), "full");
}
