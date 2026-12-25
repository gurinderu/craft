//! A branch's periodic re-read (`fullEvery` of 2 and above) runs at light depth whatever depth was
//! asked, and its report and record say so; a first round keeps the depth asked (realm
//! @nick/craft, node #1057).

mod common;

use common::periodic::{at, filed_depth, fix, report, run};
use common::{fixture, rounds};
use craft_review::step::{self, StartOptions};
use serde_json::json;

#[test]
fn a_periodic_re_read_asked_at_full_depth_runs_light_and_says_why() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let first = StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, "r1")
    };
    let (started, done) = run(&first);
    assert_eq!(
        started["light"],
        json!(false),
        "a first round keeps its depth"
    );
    assert_eq!(done["reReview"].get("lightened"), None);
    assert_eq!(filed_depth(&runs.join("r1")), "full");

    fix(repo.path(), 2);
    let (started, done) = run(&StartOptions {
        full_every: 2,
        ..at(repo.path(), runs, "r2")
    });
    assert_eq!(started["light"], json!(true), "{started}");
    assert_eq!(
        started["extra"]["how"],
        json!("off"),
        "the repository's own reviewers stay as a full review asked them"
    );
    assert_eq!(done["reReview"]["scope"], json!("rescan"));
    assert_eq!(done["reReview"]["lightened"], json!(true), "{done}");
    assert_eq!(filed_depth(&runs.join("r2")), "light");
    assert_eq!(
        done["verdict"],
        json!("Warning"),
        "a light round never approves"
    );
    says_why(&report(&done), done["line"].as_str().unwrap());
}

#[test]
fn every_third_round_of_the_default_period_runs_light() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    let asked = |name| StartOptions {
        full_every: 3,
        ..at(repo.path(), runs, name)
    };
    run(&asked("r1"));
    fix(repo.path(), 2);
    let (started, _) = run(&asked("r2"));
    assert_eq!(started["light"], json!(false), "round 2 is off the period");
    fix(repo.path(), 3);
    let (started, done) = run(&asked("r3"));
    assert_eq!(started["light"], json!(true), "{started}");
    assert_eq!(done["reReview"]["lightened"], json!(true), "{done}");
    assert_eq!(filed_depth(&runs.join("r3")), "light");
}

#[test]
fn a_periodic_re_read_asked_light_lowers_nothing() {
    let repo = fixture(true);
    let runs = tempfile::tempdir().unwrap();
    let runs = runs.path();
    run(&at(repo.path(), runs, "r1"));
    fix(repo.path(), 2);
    let (started, done) = run(&StartOptions {
        full_every: 2,
        light: true,
        ..at(repo.path(), runs, "r2")
    });
    assert_eq!(started["light"], json!(true));
    assert_eq!(done["reReview"].get("lightened"), None, "{done}");
    assert!(!report(&done).contains("not the full depth asked"));
}

/// The report `text` and the verdict `line` of a lowered round name the period and the way to a
/// full review, and never an asked light depth.
fn says_why(text: &str, line: &str) {
    assert!(
        text.contains("this periodic re-read ran at light depth, not the full depth asked"),
        "{text}"
    );
    assert!(
        text.contains("full depth was asked, but this round was the branch's periodic re-read"),
        "{text}"
    );
    assert!(
        !text.contains("Re-run without `depth`") && !text.contains("(`fresh`)"),
        "a periodic round is not made full by asking for full depth, nor by a new chain: {text}"
    );
    // Its own section's, not the verdict line's above it.
    let section = text.split_once("## Light pass").map_or("", |(_, s)| s);
    assert!(
        section.contains("run the next round with `fullEvery=1` at full depth"),
        "{section}"
    );
    assert!(
        line.contains("the branch's periodic re-read (fullEvery), run light")
            && line.contains("`fullEvery=1` at full depth"),
        "{line}"
    );
    assert!(
        !line.contains("depth=light") && !line.contains("depth=full"),
        "full depth was asked: {line}"
    );
}

/// The way to a full review the lowered round names, on its own head and with findings open: it reads
/// the whole diff at full depth and judges what the chain left open.
#[test]
fn a_full_every_1_round_after_a_lowered_one_is_full_and_judges_its_open_findings() {
    let (repo, runs) = (rounds::repo(), tempfile::tempdir().unwrap());
    let (d, runs) = (repo.path(), runs.path());
    rounds::round_one(d, runs);
    fix(d, 2);
    let every = |name, full_every| StartOptions {
        full_every,
        ..at(d, runs, name)
    };
    let drive = |asked: &StartOptions| {
        let s = step::start(asked).unwrap();
        assert_eq!(rounds::adjudicators(&s), 2, "{s}");
        rounds::drive(&asked.run_dir, s, &[])
    };
    let lowered = drive(&every("r2", 2));
    assert_eq!(lowered["reReview"]["lightened"], json!(true), "{lowered}");
    let done = drive(&every("r3", 1));
    let rr = &done["reReview"];
    assert_eq!(
        (&rr["scope"], rr.get("lightened")),
        (&json!("rescan"), None)
    );
    assert_eq!(rr["stillOpen"], json!(2), "{rr}");
    assert_eq!(filed_depth(&runs.join("r3")), "full");
    assert_eq!(done["verdict"], json!("Block"));
}
