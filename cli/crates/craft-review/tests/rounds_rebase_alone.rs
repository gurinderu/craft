//! What a round with nothing but a rebase since the last one leaves undone (realm @nick/craft, node
//! #1059).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::moved::rebased_over;
use common::rebased::{Stop, incomplete_of, stopped};
use common::rounds::{at, clean_round, commit, drive, ended_at_once, link_of, repo, round_one};
use common::{git, ids};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The run `name` started and driven to its end, `full_every` its period; what it reviewed.
fn round(repo: &Path, runs: &Path, name: &str, full_every: u32) -> Value {
    let asked = StartOptions {
        full_every,
        ..at(repo, runs, name)
    };
    let s = step::start(&asked).unwrap();
    let done = drive(&asked.run_dir, s, &[]);
    if done["lensRounds"] == json!([]) {
        return json!("nothing");
    }
    done["reReview"]["scope"].clone()
}

fn state_of(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap()
}

fn fix(repo: &Path, n: u8) {
    commit(repo, "src/lib.rs", &format!("pub fn f() -> u8 {{ {n} }}\n"));
}

fn rebase(repo: &Path, n: u8) {
    rebased_over(repo, "src/other.rs", &format!("pub fn g() {{}}\n// {n}\n"));
}

/// The period fell on a round with nothing to read but a rebase, which takes the round's number:
/// the whole re-read is owed to the next round with something new, once.
#[test]
fn a_whole_re_read_a_lone_rebase_put_off_is_done_by_the_next_round_with_something_new() {
    for again in [false, true] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let (d, r) = (repo.path(), runs.path());
        round_one(d, r);
        fix(d, 2);
        assert_eq!(round(d, r, "r2", 3), json!("fixes"));
        rebase(d, 1);
        assert_eq!(round(d, r, "r3", 3), json!("nothing"));
        assert_eq!(link_of(&r.join("r3"))["owed"], json!(true));
        let report = std::fs::read_to_string(r.join("r3/report.md")).unwrap();
        assert!(report.contains("whole re-read `fullEvery` calls for is left to the next round"));
        if again {
            rebase(d, 2);
            assert_eq!(round(d, r, "r3b", 7), json!("nothing"));
        }
        fix(d, 3);
        assert_eq!(round(d, r, "r4", 7), json!("rescan"), "again: {again}");
        let state = state_of(&r.join("r4"));
        let why = state["chain"]["rescan"].as_str().unwrap();
        let due = "it was due on an earlier round, which had nothing but a rebase to read";
        assert!(why.ends_with(due), "{why}");
        let link = link_of(&r.join("r4"));
        assert_eq!(link.get("owed"), None, "done: {link}");
        fix(d, 4);
        assert_eq!(round(d, r, "r5", 7), json!("fixes"), "again: {again}");
    }
}

/// A round asked never to re-read (`--full-every 0`) reads its fixes and leaves the re-read owed,
/// whether it finishes or stops.
#[test]
fn a_round_that_reads_its_fixes_alone_leaves_the_re_read_owed() {
    for stop in [false, true] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let (d, r) = (repo.path(), runs.path());
        round_one(d, r);
        rebase(d, 1);
        assert_eq!(round(d, r, "r2", 2), json!("nothing"));
        fix(d, 2);
        if stop {
            stopped(d, r, "r3", false, false, Stop::Killed);
        } else {
            assert_eq!(round(d, r, "r3", 0), json!("fixes"));
        }
        let link = link_of(&r.join("r3"));
        assert_eq!(link["owed"], json!(true), "stop: {stop}");
        fix(d, 3);
        assert_eq!(round(d, r, "r4", 7), json!("rescan"), "stop: {stop}");
    }
}

/// A whole re-read that stopped, or lost a lens, has not been done.
#[test]
fn a_whole_re_read_that_ends_incomplete_is_still_owed() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let (d, r) = (repo.path(), runs.path());
    round_one(d, r);
    rebase(d, 1);
    assert_eq!(round(d, r, "r2", 2), json!("nothing"));
    fix(d, 2);
    let asked = |name| StartOptions {
        full_every: 7,
        ..at(d, r, name)
    };
    assert_eq!(step::start(&asked("r3")).unwrap()["done"], json!(false));
    let why = craft_review::rereview::interrupted::file_saved(&r.join("r3"));
    assert!(why.is_none(), "{why:?}");
    incomplete_of(&asked("r4"));
    for name in ["r3", "r4"] {
        let link = link_of(&r.join(name));
        assert_eq!(
            (&link["incomplete"], &link["owed"]),
            (&json!(true), &json!(true)),
            "{name}"
        );
    }
}

/// Nothing after the rebase, but the run asks for a closer reading than the branch's rounds gave:
/// the whole branch is read, as with nothing new at all.
#[test]
fn a_run_that_asks_more_than_the_branchs_rounds_covered_reads_the_whole_branch() {
    type Ask = fn(StartOptions) -> StartOptions;
    let light: Ask = |o| StartOptions { light: true, ..o };
    let full: Ask = |o| o;
    let every: Ask = |o| StartOptions {
        all_lenses: true,
        ..o
    };
    let strict: Ask = |o| StartOptions { strict: true, ..o };
    let chosen: Ask = |o| StartOptions {
        allowed: Some(vec!["rust:errors".into(), "rust:security".into()]),
        ..o
    };
    let newer: Ask = |o| StartOptions {
        craft_version: Some("9.9.10".into()),
        models: Some("other".into()),
        ..o
    };
    for (n, (first, then, why)) in [
        (light, full, "at light depth"),
        (full, every, "without every lens"),
        (full, strict, "without strict mode"),
        (full, chosen, "with another choice of lenses"),
        (full, light, ""),
        (light, light, ""),
        (full, newer, ""),
    ]
    .into_iter()
    .enumerate()
    {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let (d, r) = (repo.path(), runs.path());
        clean_round(&first(at(d, r, "r1")));
        rebase(d, 1);
        let asked = then(at(d, r, "r2"));
        if why.is_empty() {
            ended_at_once(&step::start(&asked).unwrap());
            continue;
        }
        let s = common::rounds::read_again(&asked, why);
        assert!(ids(&s).contains(&"scout-rust".to_owned()), "{n}: {s}");
    }
}

/// A fix commit no lens reads.
fn inert(repo: &Path) {
    std::fs::write(repo.join("Cargo.lock"), "version = 4\n").unwrap();
    git(repo, &["add", "."]);
    git(repo, &["commit", "-qm", "fix: lock"]);
}

/// The repeat after a lone rebase, or after fix commits with nothing in them for a lens, takes over
/// the outcome of a round no lens read: its record says so, as that round's does, or a hook would
/// count it as a review of the whole change.
#[test]
fn the_repeat_of_a_round_no_lens_read_is_no_full_review() {
    for what in ["a rebase", "an inert fix"] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let (d, r) = (repo.path(), runs.path());
        clean_round(&at(d, r, "r1"));
        // The repeat of a round that read the whole change stands for it.
        let same = step::start(&at(d, r, "r1-again")).unwrap();
        assert_eq!(same["lensScope"], json!("full"));
        if what == "a rebase" {
            rebase(d, 1);
        } else {
            inert(d);
        }
        for name in ["r2", "r3"] {
            let s = step::start(&at(d, r, name)).unwrap();
            ended_at_once(&s);
            assert_eq!(s["verdict"], json!("Warning (nothing to review)"), "{what}");
            assert_eq!(s["lensScope"], json!("delta"), "{what}: {name}");
        }
        let round = &state_of(&r.join("r3"))["chain"]["unchanged"]["round"];
        assert_eq!(*round, json!(2), "the repeat");
    }
}

/// A delta asked from the last reviewed commit, which the rebase set off the branch, reads no more
/// than a plain run does.
#[test]
fn a_delta_over_a_lone_rebase_reads_nothing() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let (d, r) = (repo.path(), runs.path());
    let r1 = clean_round(&at(d, r, "r1"));
    rebase(d, 1);
    let s = step::start(&StartOptions {
        base: Some(r1["head"].as_str().unwrap().to_owned()),
        delta: true,
        ..at(d, r, "r2")
    })
    .unwrap();
    ended_at_once(&s);
    assert_eq!(s["verdict"], json!("Warning (nothing to review)"));
    assert_eq!(s["reReview"]["rebased"]["from"], r1["head"]);
}
