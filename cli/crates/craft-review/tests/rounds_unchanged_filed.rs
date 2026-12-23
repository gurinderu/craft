//! A round of the branch that filed its outcome on the very commit another round read, since that
//! one started, or a run that finished there and files none, takes that one's verdict from the next repeat, whatever its own: it may have found
//! what the other did not. The repeat reads the whole diff once (realm @nick/craft, node #1054).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::time::Duration;

use common::approved::{Approved, dated, edited};
use common::git;
use common::periodic::stop_on_limit;
use common::restart::package;
use common::rounds::{at, clean_round, commit, drive, ended_at_once, found, link_of};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// What the reason says of another round that filed its outcome.
const FILED: &str = "another round of the branch filed its outcome on this very commit";
/// What it says of a finished run that files none.
const OUTSIDE: &str = "finished outside the branch's chain of rounds";
/// What it says of one whose link cannot be read.
const UNREADABLE: &str = "the round link of a run";

/// Two rounds side by side: `early` starts, `r1` starts after it and approves, and only then does
/// `early`, asked what `ask` adds, finish, its lenses reporting `first`.
fn overlapping(ask: impl Fn(&mut StartOptions), first: &[Value]) -> Approved {
    overlapping_over(None, ask, first)
}

/// [`overlapping`], `r1` reading the part `path` of the branch.
fn overlapping_over(
    path: Option<&str>,
    ask: impl Fn(&mut StartOptions),
    first: &[Value],
) -> Approved {
    let (repo, runs) = (package(), tempfile::tempdir().unwrap());
    let mut early = at(repo.path(), runs.path(), "early");
    ask(&mut early);
    let begun = step::start(&early).unwrap();
    std::thread::sleep(Duration::from_millis(5));
    let path = path.map(str::to_owned);
    let done = clean_round(&StartOptions {
        path: path.clone(),
        ..at(repo.path(), runs.path(), "r1")
    });
    assert_eq!(done["verdict"], json!("Approve"), "{done}");
    let head = done["head"].as_str().unwrap().to_owned();
    drive(&early.run_dir, begun, first);
    Approved {
        repo,
        runs,
        gate: tempfile::tempdir().unwrap(),
        head,
        path,
    }
}

/// The verdict of the round started last is not the last word on the commit: one begun before it
/// and finished after it blocked, or approved past what it alone was asked.
#[test]
fn a_round_begun_earlier_and_finished_later_ends_the_verdict_beside_it() {
    let high = [found("High", "RS-X", "X: f returns 1")];
    for (first, verdict) in [(&high[..], "Block"), (&[], "Approve")] {
        let b = overlapping(|_| {}, first);
        let link = link_of(&b.run("early"));
        assert_eq!(link["covered"]["verdict"], json!(verdict));
        b.reads_once(&b.at("r3"), FILED);
    }
}

/// No two agents at once: a round stopped on a limit, its neighbour approved, then resumed to a
/// Block.
#[test]
fn a_round_resumed_to_a_block_after_its_neighbour_approved_ends_that_verdict() {
    let (repo, runs) = (package(), tempfile::tempdir().unwrap());
    let early = at(repo.path(), runs.path(), "early");
    stop_on_limit(&early);
    std::thread::sleep(Duration::from_millis(5));
    let done = clean_round(&at(repo.path(), runs.path(), "r1"));
    assert_eq!(done["verdict"], json!("Approve"), "{done}");
    let b = Approved {
        head: done["head"].as_str().unwrap().to_owned(),
        gate: tempfile::tempdir().unwrap(),
        repo,
        runs,
        path: None,
    };
    // The link the stop left is older than the round that approved.
    b.keeps("before", "Approve");
    let on = step::Said {
        resume: true,
        ..step::Said::default()
    };
    let s = step::submit_with(&early.run_dir, None, &on).unwrap();
    let high = [found("High", "RS-X", "X: f returns 1")];
    let done = drive(&early.run_dir, s, &high);
    assert_eq!(done["verdict"], json!("Block"), "{done}");
    b.reads_once(&b.at("r3"), FILED);
}

/// A round cut short leaves its link with what it had found by then: two such, both begun before
/// the round that approved and stopped while it ran, cost one re-read together.
#[test]
fn rounds_stopped_since_end_the_verdict_beside_them_once() {
    let (repo, runs) = (package(), tempfile::tempdir().unwrap());
    let kept = at(repo.path(), runs.path(), "r1");
    let (one, two) = (
        at(repo.path(), runs.path(), "one"),
        at(repo.path(), runs.path(), "two"),
    );
    step::start(&one).unwrap();
    step::start(&two).unwrap();
    std::thread::sleep(Duration::from_millis(5));
    let s = step::start(&kept).unwrap();
    for o in [&one, &two] {
        let stopped = step::Said {
            limit: Some("You've hit your limit"),
            ..step::Said::default()
        };
        step::submit_with(&o.run_dir, None, &stopped).unwrap();
        assert_eq!(link_of(&o.run_dir)["incomplete"], json!(true));
    }
    let done = drive(&kept.run_dir, s, &[]);
    assert_eq!(done["verdict"], json!("Approve"), "{done}");
    let b = Approved {
        head: done["head"].as_str().unwrap().to_owned(),
        gate: tempfile::tempdir().unwrap(),
        repo,
        runs,
        path: None,
    };
    b.reads_once(&b.at("r3"), FILED);
}

/// Rounds one after another are no neighbours: what the later one was started after, it was built
/// on, and an edit of the older link since is no outcome filed.
#[test]
fn a_round_over_before_the_kept_one_started_does_not_count() {
    let b = Approved::new();
    let strict = |name: &str| StartOptions {
        strict: true,
        ..b.at(name)
    };
    std::thread::sleep(Duration::from_millis(5));
    clean_round(&strict("r2"));
    edited(&b.run("r1").join("round.json"), |l| {
        l["ledger"] = json!([]);
    });
    ended_at_once(&step::start(&strict("r3")).unwrap());
}

/// What a round of the whole branch blocked on may lie in the part another round approved, and what
/// one of a part blocked on lies in the whole; two parts may share a file.
#[test]
fn a_round_of_another_part_of_the_branch_ends_the_verdict_beside_it() {
    let high = [found("High", "RS-X", "X: f returns 1")];
    let parts = [
        (Some("src"), None),
        (None, Some("src")),
        (Some("src"), Some("src/lib.rs")),
    ];
    for (kept, other) in parts {
        let ask = |o: &mut StartOptions| o.path = other.map(str::to_owned);
        let b = overlapping_over(kept, ask, &high);
        let link = link_of(&b.run("early"));
        assert_eq!(link["covered"]["verdict"], json!("Block"));
        assert_eq!(
            link["scope"].as_str().unwrap_or_default(),
            other.unwrap_or_default()
        );
        b.reads_once(&b.at("r3"), FILED);
    }
}

/// How a run is asked, and on which branch, none for a detached `HEAD`.
type Out = (bool, Option<&'static str>);

/// A branch round 1 approved, and beside it the finished run `out` of the same commit, its lenses
/// reporting `first`, which files no link.
fn beside_unfiled((nested, branch): Out, first: &[Value]) -> Approved {
    let b = Approved::new();
    match branch {
        Some("main") => {}
        Some(name) => git(b.repo.path(), &["checkout", "-q", "-b", name]),
        None => git(b.repo.path(), &["checkout", "-q", "--detach"]),
    }
    let out = StartOptions {
        nested,
        ..b.at("out")
    };
    let done = drive(&out.run_dir, step::start(&out).unwrap(), first);
    assert_eq!(done["done"], json!(true), "{done}");
    assert!(!b.run("out").join("round.json").exists());
    git(b.repo.path(), &["checkout", "-q", "main"]);
    b
}

/// A run inside another workflow, or of a commit no branch has checked out, files nothing for the
/// branch's rounds, and what it found stands in its own state: a Block, or an Approve that may
/// have named a finding below it.
#[test]
fn a_finished_run_out_of_the_chain_ends_the_verdict_beside_it() {
    let high = [found("High", "RS-X", "X: f returns 1")];
    for out in [(false, None), (true, Some("main")), (true, None)] {
        for first in [&high[..], &[]] {
            let b = beside_unfiled(out, first);
            b.reads_once(&b.at("r3"), OUTSIDE);
        }
    }
}

#[test]
fn a_run_out_of_the_chain_of_another_branch_or_repository_does_not_count() {
    beside_unfiled((true, Some("other")), &[]).keeps("r3", "Approve");
    for out in [(false, None), (true, Some("main"))] {
        let b = beside_unfiled(out, &[]);
        edited(&b.run("out").join("state.json"), |s| {
            s["chain"]["repo"] = json!("/another/.git");
        });
        b.keeps("r3", "Approve");
    }
}

/// One still going has come to nothing yet.
#[test]
fn a_run_out_of_the_chain_still_going_does_not_count() {
    let b = Approved::new();
    let nested = StartOptions {
        nested: true,
        ..b.at("out")
    };
    let s = step::start(&nested).unwrap();
    assert_eq!(s["done"], json!(false), "{s}");
    b.keeps("r3", "Approve");
}

#[test]
fn a_round_on_another_commit_or_branch_does_not_count() {
    let b = Approved::new();
    commit(b.repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    git(b.repo.path(), &["checkout", "-q", "-b", "other"]);
    clean_round(&b.at("elsewhere"));
    git(b.repo.path(), &["reset", "-q", "--hard", &b.head]);
    clean_round(&b.at("other"));
    git(b.repo.path(), &["checkout", "-q", "main"]);
    git(b.repo.path(), &["reset", "-q", "--hard", &b.head]);
    b.keeps("r3", "Approve");
}

#[test]
fn a_round_of_another_repository_does_not_count() {
    let b = overlapping(|_| {}, &[]);
    edited(&b.run("early").join("round.json"), |l| {
        l["repo"] = json!("/another/.git");
    });
    b.keeps("r3", "Approve");
}

/// A link another craft wrote may be read by no rule of this one: of this branch on this
/// commit it counts whatever it says, of another branch or repository it does not.
#[test]
fn a_link_of_another_format_counts_when_it_is_of_this_branch_on_this_commit() {
    for (key, of, counts) in [
        ("branch", "main", true),
        ("branch", "other", false),
        ("scope", "src", true),
        ("repo", "/another/.git", false),
        ("head", "0000", false),
    ] {
        let b = overlapping(|_| {}, &[]);
        edited(&b.run("early").join("round.json"), |l| {
            l["version"] = json!(9);
            l[key] = json!(of);
        });
        if counts {
            b.reads_once(&b.at("r3"), UNREADABLE);
        } else {
            b.keeps("r3", "Approve");
        }
    }
}

/// What a broken link holds beside an approved branch.
type Text = fn(&Approved) -> String;

/// A link that is not whole: counted when it names this commit or none, once, as the round read
/// for it is newer; never when it names another commit, was written before the round, or is dated
/// later than now, which would count for ever.
#[test]
fn a_broken_link_makes_the_branch_read_once_and_no_more() {
    let here = |b: &Approved| format!("{{\"version\": 1, \"head\": \"{}\"", b.head);
    let elsewhere = |_: &Approved| "{\"version\": 1, \"head\": \"0000\"".to_owned();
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
        let link = b.run("broken").join("round.json");
        std::fs::write(&link, text(&b)).unwrap();
        dated(&link, secs);
        if counts {
            b.reads_once(&b.at("r3"), UNREADABLE);
        } else {
            b.keeps("r3", "Approve");
        }
    }
}
