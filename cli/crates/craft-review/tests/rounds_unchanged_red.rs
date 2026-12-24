//! A run its red gate ended on the very commit a round read takes that round's verdict from the
//! next repeat, whether it left a restart marker (`fresh`) or nothing at all: the repeat reads the
//! whole diff once, and its own round is the one the repeats after it keep (realm @nick/craft, node
//! #1054).

mod common;

use std::path::Path;
use std::time::Duration;

use common::approved::{Approved, dated, edited};
use common::git;
use common::restart::{package, red, red_fresh, red_plain};
use common::rounds::{at, clean_round, commit, ended_at_once, read_again};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// What the reason says of a run a red gate ended.
const RED: &str = "was ended by a red gate";
/// What it says of a run whose state cannot be read.
const UNREADABLE: &str = "cannot be read";

#[test]
fn a_plain_red_run_on_the_same_commit_ends_the_verdict_before_it() {
    let b = Approved::new();
    red_plain(b.at("r2"), b.gate.path());
    b.reads_once(&b.at("r3"), RED);
}

/// The marker a `fresh` delta steps past counts as the plain run does, though the delta asks for
/// the round before it by its head.
#[test]
fn a_fresh_delta_past_a_marker_on_the_same_commit_reads_again() {
    let b = Approved::new();
    red_fresh(b.repo.path(), b.runs.path(), "r2", b.gate.path());
    let delta = StartOptions {
        fresh: true,
        delta: true,
        base: Some(b.head.clone()),
        ..b.at("r3")
    };
    b.reads_once(&delta, RED);
}

/// The re-read is the depth asked, on the round the period falls on too.
#[test]
fn the_reading_a_red_run_asks_for_runs_at_the_depth_asked() {
    let b = Approved::new();
    red_plain(b.at("r2"), b.gate.path());
    let s = read_again(
        &StartOptions {
            full_every: 2,
            ..b.at("r3")
        },
        RED,
    );
    assert_eq!(s["reReview"]["lightened"], json!(null), "{s}");
    let state = std::fs::read_to_string(b.run("r3").join("state.json")).unwrap();
    let state: Value = serde_json::from_str(&state).unwrap();
    assert_eq!(state["light"], json!(false));
}

#[test]
fn a_red_run_on_another_commit_does_not_count() {
    let b = Approved::new();
    commit(b.repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    red_plain(b.at("r2"), b.gate.path());
    git(b.repo.path(), &["reset", "-q", "--hard", &b.head]);
    b.keeps("r3", "Approve");
}

#[test]
fn a_red_run_of_another_branch_or_repository_does_not_count() {
    let b = Approved::new();
    git(b.repo.path(), &["checkout", "-q", "-b", "other"]);
    red_plain(b.at("branch"), b.gate.path());
    git(b.repo.path(), &["checkout", "-q", "main"]);
    red_plain(b.at("elsewhere"), b.gate.path());
    edited(&b.run("elsewhere").join("state.json"), |s| {
        s["chain"]["repo"] = json!("/another/.git");
    });
    b.keeps("r3", "Approve");
}

/// A build broken in one directory of the branch is broken in the branch, whoever asked for the
/// run; and one on a commit checked out by no name may be of this branch.
#[test]
fn a_red_run_of_the_same_commit_counts_whatever_part_of_the_branch_it_was_of() {
    let ask: [fn(&mut StartOptions); 2] = [|o| o.path = Some("src".into()), |o| o.nested = true];
    for ask in ask {
        let b = Approved::new();
        let mut part = b.at("part");
        ask(&mut part);
        red_plain(part, b.gate.path());
        b.reads_once(&b.at("r3"), RED);
    }
    let b = Approved::new();
    git(b.repo.path(), &["checkout", "-q", "--detach"]);
    red_plain(b.at("detached"), b.gate.path());
    git(b.repo.path(), &["checkout", "-q", "main"]);
    b.reads_once(&b.at("r3"), RED);
}

#[test]
fn a_red_run_over_before_the_round_started_does_not_count() {
    let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
    red_plain(at(repo.path(), runs.path(), "r0"), gate.path());
    std::thread::sleep(Duration::from_millis(50));
    let first = clean_round(&at(repo.path(), runs.path(), "r1"));
    assert_eq!(first["verdict"], json!("Approve"), "{first}");
    ended_at_once(&step::start(&at(repo.path(), runs.path(), "r2")).unwrap());
}

/// A state another craft wrote may tell its gate otherwise: of this branch on this commit it
/// counts whatever it says, of another it does not.
#[test]
fn a_run_of_another_format_counts_when_it_is_of_this_branch_on_this_commit() {
    for (version, branch, counts) in [(8, "main", true), (6, "main", true), (8, "other", false)] {
        let b = Approved::new();
        b.keeps("r2", "Approve");
        edited(&b.run("r2").join("state.json"), |s| {
            s["version"] = json!(version);
            s["chain"]["branch"] = json!(branch);
        });
        if counts {
            b.reads_once(&b.at("r3"), UNREADABLE);
        } else {
            b.keeps("r3", "Approve");
        }
    }
}

/// What a broken state holds beside an approved branch.
type Text = fn(&Approved) -> String;

/// A state that is not whole: counted when it names this commit or none, once, as the round read
/// for it is newer; never when it names another commit, was written before the round, or is dated
/// later than now, which would count for ever.
#[test]
fn a_broken_neighbour_makes_the_branch_read_once_and_no_more() {
    let here = |b: &Approved| format!("{{\"version\": 7, \"diff\": {{\"head\": \"{}\"", b.head);
    let elsewhere = |_: &Approved| "{\"version\": 7, \"diff\": {\"head\": \"0000\"".to_owned();
    let empty = |_: &Approved| String::new();
    let cases: [(Text, i64, bool); 5] = [
        (here, 0, true),
        (elsewhere, 0, false),
        (empty, 0, true),
        (empty, -3600, false),
        (empty, 3600, false),
    ];
    for (text, secs, counts) in cases {
        let b = Approved::new();
        std::fs::create_dir(b.run("broken")).unwrap();
        let state = b.run("broken").join("state.json");
        std::fs::write(&state, text(&b)).unwrap();
        dated(&state, secs);
        if counts {
            b.reads_once(&b.at("r3"), UNREADABLE);
        } else {
            b.keeps("r3", "Approve");
        }
    }
}

/// A red run's state says what it came to whatever its date: only a broken one is passed over for
/// being dated later than now.
#[test]
fn a_red_run_dated_later_than_now_counts() {
    let b = Approved::new();
    red_plain(b.at("r2"), b.gate.path());
    dated(&b.run("r2").join("state.json"), 3600);
    read_again(&b.at("r3"), RED);
}

/// What lies beside the runs and is no review of a chain: a directory with no state, a file, and
/// another kind's run, though it names this commit.
#[test]
fn what_is_no_review_beside_the_runs_does_not_count() {
    let b = Approved::new();
    std::fs::create_dir(b.run("bare")).unwrap();
    std::fs::write(b.run("index.json"), "{").unwrap();
    std::fs::create_dir(b.run("audit")).unwrap();
    let audit = json!({"version": 4, "head": b.head, "gate": {"tracks": [{"status": "fail"}]}});
    std::fs::write(b.run("audit").join("state.json"), audit.to_string()).unwrap();
    std::fs::create_dir(b.run("triage")).unwrap();
    std::fs::write(b.run("triage").join("state.json"), "{\"version\": 1}").unwrap();
    b.keeps("r3", "Approve");
}

/// A run directory that may not be entered counts once, as its state cannot be read.
#[cfg(unix)]
#[test]
fn a_run_directory_that_cannot_be_entered_makes_the_branch_read_once() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |p: &Path, m| {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
    };
    let b = Approved::new();
    let shut = b.run("shut");
    std::fs::create_dir(&shut).unwrap();
    std::fs::write(shut.join("state.json"), "{}").unwrap();
    mode(&shut, 0o000);
    if std::fs::read_dir(&shut).is_ok() {
        // A user who enters any directory reads a whole state of no chain there.
        b.keeps("r3", "Approve");
    } else {
        b.reads_once(&b.at("r3"), UNREADABLE);
    }
    mode(&shut, 0o700);
}
