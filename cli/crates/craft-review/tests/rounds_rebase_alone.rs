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
use common::rounds::{at, commit, drive, link_of, repo, round_one};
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
