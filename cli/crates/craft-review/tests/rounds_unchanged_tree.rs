//! A round nothing changed before inherits the last verdict only for the very commit and range the
//! branch's rounds read: any other case reads the whole diff again and says why (realm
//! @nick/craft, node #1054).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::git;
use common::rounds::{
    at, clean_round, commit, drive, ended_at_once, link_of, read_again, repo, round_one,
};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

const FIXED: &str = "pub fn f() -> u8 { 2 }\n";

/// Rewrites the link of the run in `run` with `edit`.
fn edit_link(run: &Path, edit: impl FnOnce(&mut Value)) {
    let mut link = link_of(run);
    edit(&mut link);
    std::fs::write(run.join("round.json"), link.to_string()).unwrap();
}

#[test]
fn a_wider_base_than_the_rounds_read_from_reads_it_all() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    commit(repo.path(), "src/lib.rs", FIXED);
    clean_round(&StartOptions {
        base: Some("HEAD~1".into()),
        ..at(repo.path(), runs.path(), "r1")
    });
    let whole = at(repo.path(), runs.path(), "r2");
    let s = read_again(&whole, "as far back as this run's base");
    // Read whole once, the branch is covered from there, and from any later commit.
    drive(&whole.run_dir, s, &[]);
    ended_at_once(&step::start(&at(repo.path(), runs.path(), "r3")).unwrap());
    let narrower = StartOptions {
        base: Some("HEAD~1".into()),
        ..at(repo.path(), runs.path(), "r4")
    };
    ended_at_once(&step::start(&narrower).unwrap());
}

/// The base's name does not matter, only where the branch leaves it.
#[test]
fn a_first_delta_covers_its_own_range_and_no_more() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let base = commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 1 }\n");
    commit(repo.path(), "src/lib.rs", FIXED);
    let delta = |name: &str, base: &str| StartOptions {
        base: Some(base.to_owned()),
        delta: true,
        ..at(repo.path(), runs.path(), name)
    };
    clean_round(&delta("r1", &base));
    ended_at_once(&step::start(&delta("r2", "HEAD~1")).unwrap());
    read_again(
        &at(repo.path(), runs.path(), "r3"),
        "as far back as this run's base",
    );
}

#[test]
fn a_round_over_uncommitted_edits_since_discarded_vouches_for_no_commit() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    std::fs::write(repo.path().join("src/lib.rs"), FIXED).unwrap();
    clean_round(&at(repo.path(), runs.path(), "r1"));
    git(repo.path(), &["checkout", "-q", "--", "."]);
    read_again(
        &at(repo.path(), runs.path(), "r2"),
        "read uncommitted changes",
    );
    // Nor do the rounds built on it: what the edits hid was read by none of them.
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 1 }\n");
    clean_round(&at(repo.path(), runs.path(), "r3"));
    read_again(
        &at(repo.path(), runs.path(), "r4"),
        "read uncommitted changes",
    );
}

/// The same tree under another commit is another branch: a merge that kept the branch's side undoes
/// the trunk's change, and no round read that.
#[test]
fn the_same_tree_under_a_new_commit_is_read_again() {
    const WHY: &str = "HEAD is another commit";
    let merged = repo();
    let runs = tempfile::tempdir().unwrap();
    clean_round(&at(merged.path(), runs.path(), "r1"));
    let d = merged.path();
    git(d, &["checkout", "-q", "-b", "trunk", "origin/main"]);
    commit(d, "src/other.rs", "pub fn g() -> u8 { 7 }\n");
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(d, &["checkout", "-q", "main"]);
    git(d, &["merge", "-q", "-s", "ours", "--no-edit", "trunk"]);
    read_again(&at(d, runs.path(), "r2"), WHY);

    let reverted = repo();
    let runs = tempfile::tempdir().unwrap();
    clean_round(&at(reverted.path(), runs.path(), "r1"));
    commit(reverted.path(), "src/lib.rs", FIXED);
    git(reverted.path(), &["revert", "--no-edit", "HEAD"]);
    read_again(&at(reverted.path(), runs.path(), "r2"), WHY);
}

#[test]
fn a_commit_outside_the_path_reviewed_is_read_again() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let only = |name: &str| StartOptions {
        path: Some("src/lib.rs".into()),
        ..at(repo.path(), runs.path(), name)
    };
    clean_round(&only("r1"));
    ended_at_once(&step::start(&only("r2")).unwrap());
    // Nor is a tree with edits outside it the commit the round read.
    std::fs::write(repo.path().join("src/other.rs"), "pub fn g() -> u8 { 1 }\n").unwrap();
    read_again(
        &only("edited"),
        "the working tree holds uncommitted changes",
    );
    git(repo.path(), &["commit", "-qam", "fix: g"]);
    read_again(&only("r3"), "HEAD is another commit");
}

#[test]
fn an_unfinished_round_whose_commits_were_reverted_is_read_again() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let from = clean_round(&at(repo.path(), runs.path(), "r1"))["head"].clone();
    commit(repo.path(), "src/lib.rs", FIXED);
    clean_round(&at(repo.path(), runs.path(), "r2"));
    edit_link(&runs.path().join("r2"), |l| {
        l["version"] = json!(2);
        l["incomplete"] = json!(true);
        l["from"] = from;
    });
    git(repo.path(), &["revert", "--no-edit", "HEAD"]);
    read_again(
        &at(repo.path(), runs.path(), "r3"),
        "round 2 ended INCOMPLETE",
    );
}

/// A link an older craft wrote says nothing of what its round covered.
#[test]
fn a_link_that_does_not_say_what_it_covered_is_read_again() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    clean_round(&at(repo.path(), runs.path(), "r1"));
    let link = runs.path().join("r1");
    edit_link(&link, |l| l["covered"]["verdict"] = json!(""));
    read_again(
        &at(repo.path(), runs.path(), "r2"),
        "round 1's link names no verdict",
    );
    edit_link(&link, |l| {
        l.as_object_mut().unwrap().remove("covered");
    });
    read_again(
        &at(repo.path(), runs.path(), "r3"),
        "does not say what its rounds covered",
    );
}

/// The link is filed before the report is written: a run that died between them finished nothing.
#[test]
fn a_run_that_died_past_its_link_vouches_for_nothing() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    let state = runs.path().join("r1/state.json");
    let mut s: Value = serde_json::from_str(&std::fs::read_to_string(&state).unwrap()).unwrap();
    s["phase"] = json!("verify");
    std::fs::write(&state, s.to_string()).unwrap();
    let again = |name: &str| {
        let asked = at(repo.path(), runs.path(), name);
        read_again(&asked, "round 1's run did not come to its end");
    };
    again("r2");
    std::fs::remove_file(&state).unwrap();
    again("r3");
}

const BESIDE: &str = "are not known to be the ones the branch's rounds read beside";

/// A round reads and builds the tree as it stands, a file nobody committed yet among it: an edit of
/// it, a new name or its removal is another tree. A file git ignores is none of it.
#[test]
fn untracked_files_other_than_the_ones_the_round_read_beside_are_read_again() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let start = |name: &str| at(repo.path(), runs.path(), name);
    std::fs::write(repo.path().join(".git/info/exclude"), "/built\n").unwrap();
    let helper = repo.path().join("src/helper.rs");
    let renamed = repo.path().join("src/helpers.rs");
    std::fs::write(&helper, "pub fn h() {}\n").unwrap();
    clean_round(&start("r1"));
    std::fs::write(repo.path().join("built"), "x").unwrap();
    ended_at_once(&step::start(&start("same")).unwrap());
    std::fs::rename(&helper, &renamed).unwrap();
    read_again(&start("renamed"), BESIDE);
    std::fs::rename(&renamed, &helper).unwrap();
    ended_at_once(&step::start(&start("back")).unwrap());
    std::fs::write(&helper, "pub fn i() {}\n").unwrap();
    read_again(&start("edited"), BESIDE);
    std::fs::remove_file(&helper).unwrap();
    read_again(&start("gone"), BESIDE);
}

/// Git names a repository nobody added by its directory alone: nothing it says tells an edit there.
#[test]
fn a_repository_untracked_inside_this_one_is_read_beside_again() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let nested = repo.path().join("vendor/foo");
    std::fs::create_dir_all(nested.join("src")).unwrap();
    git(&nested, &["init", "-q"]);
    std::fs::write(nested.join("src/lib.rs"), "pub fn h() {}\n").unwrap();
    clean_round(&at(repo.path(), runs.path(), "r1"));
    std::fs::write(nested.join("src/lib.rs"), "pub fn i() {}\n").unwrap();
    read_again(&at(repo.path(), runs.path(), "r2"), BESIDE);
}

/// Git reports no edit of a tracked file it was told not to watch, and the lenses read it edited.
#[test]
fn an_edit_git_was_told_not_to_watch_is_no_part_of_the_commit() {
    for (hide, show) in [
        ("--skip-worktree", "--no-skip-worktree"),
        ("--assume-unchanged", "--no-assume-unchanged"),
    ] {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        git(repo.path(), &["update-index", hide, "src/lib.rs"]);
        std::fs::write(repo.path().join("src/lib.rs"), FIXED).unwrap();
        clean_round(&at(repo.path(), runs.path(), "r1"));
        ended_at_once(&step::start(&at(repo.path(), runs.path(), "same")).unwrap());
        git(repo.path(), &["update-index", show, "src/lib.rs"]);
        git(repo.path(), &["checkout", "-q", "--", "."]);
        read_again(&at(repo.path(), runs.path(), "r2"), BESIDE);
    }
}

/// What a file git says nothing of hid from one round, a round over later fixes does not read: only
/// a whole reading beside the files as they are now vouches for the branch again.
#[test]
fn a_fix_round_beside_other_unwatched_files_vouches_for_no_round_before_it() {
    for tracked in [false, true] {
        let repo = repo();
        let d = repo.path();
        let runs = tempfile::tempdir().unwrap();
        let file = d.join(if tracked { "src/lib.rs" } else { "src/new.rs" });
        if tracked {
            git(d, &["update-index", "--skip-worktree", "src/lib.rs"]);
        }
        std::fs::write(&file, FIXED).unwrap();
        clean_round(&at(d, runs.path(), "r1"));
        if tracked {
            git(d, &["update-index", "--no-skip-worktree", "src/lib.rs"]);
            git(d, &["checkout", "-q", "--", "."]);
        } else {
            std::fs::remove_file(&file).unwrap();
        }
        commit(d, "src/other.rs", "pub fn g() -> u8 { 1 }\n");
        clean_round(&at(d, runs.path(), "r2"));
        // Nor does another round of fixes beside the same files as the last.
        commit(d, "src/other.rs", "pub fn g() -> u8 { 2 }\n");
        clean_round(&at(d, runs.path(), "r3"));
        let whole = at(d, runs.path(), "r4");
        let s = read_again(&whole, BESIDE);
        drive(&whole.run_dir, s, &[]);
        ended_at_once(&step::start(&at(d, runs.path(), "r5")).unwrap());
    }
}

/// A name that is not UTF-8 stops no review, and an edit of its file is seen.
#[cfg(target_os = "linux")]
#[test]
fn an_untracked_name_git_prints_raw_stops_no_round() {
    use std::os::unix::ffi::OsStrExt as _;
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let odd = std::ffi::OsStr::from_bytes(b"odd-\xff.txt");
    std::fs::write(repo.path().join(odd), "x").unwrap();
    clean_round(&at(repo.path(), runs.path(), "r1"));
    ended_at_once(&step::start(&at(repo.path(), runs.path(), "r2")).unwrap());
    std::fs::write(repo.path().join(odd), "xy").unwrap();
    read_again(&at(repo.path(), runs.path(), "r3"), BESIDE);
}

/// The lenses read the tree while the round runs: one still edited when it is filed is not the
/// commit.
#[test]
fn a_tree_edited_by_the_time_the_round_is_filed_vouches_for_no_commit() {
    for tracked in [true, false] {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        let file = if tracked { "src/lib.rs" } else { "src/new.rs" };
        let asked = at(repo.path(), runs.path(), "r1");
        let s = step::start(&asked).unwrap();
        std::fs::write(repo.path().join(file), FIXED).unwrap();
        drive(&asked.run_dir, s, &[]);
        if tracked {
            git(repo.path(), &["checkout", "-q", "--", "."]);
        } else {
            std::fs::remove_file(repo.path().join(file)).unwrap();
        }
        let why = if tracked {
            "uncommitted changes"
        } else {
            BESIDE
        };
        read_again(&at(repo.path(), runs.path(), "r2"), why);
    }
}

/// A delta across a merge of the trunk leaves out what the merge brought: a run whose range takes
/// it in reads it, one whose range does not is met.
#[test]
fn a_delta_that_left_the_trunk_s_commits_out_does_not_cover_a_range_holding_them() {
    let repo = repo();
    let d = repo.path();
    let runs = tempfile::tempdir().unwrap();
    git(d, &["branch", "work"]);
    git(d, &["checkout", "-q", "-b", "trunk", "HEAD~1"]);
    commit(d, "src/other.rs", "pub fn g() -> u8 { 1 }\n");
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(d, &["checkout", "-q", "work"]);
    git(d, &["merge", "-q", "--no-edit", "trunk"]);
    commit(d, "src/lib.rs", FIXED);
    let from = |name: &str, delta: bool| StartOptions {
        base: Some("HEAD~2".into()),
        delta,
        ..at(d, runs.path(), name)
    };
    let one = clean_round(&from("r1", true));
    assert!(one["deltaBase"]["synthetic"].is_string(), "{one}");
    ended_at_once(&step::start(&from("again", true)).unwrap());
    read_again(
        &from("whole", false),
        "left out what a merge of the trunk brought",
    );
    // From a base that holds the trunk's commit, the range is the branch's own.
    let own = StartOptions {
        base: Some("HEAD~1".into()),
        ..at(d, runs.path(), "own")
    };
    ended_at_once(&step::start(&own).unwrap());
}

#[test]
fn a_finding_its_author_dismissed_since_is_judged_again() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    edit_link(&runs.path().join("r1"), |l| {
        l["ledger"][0]["disposition"] = json!("rejected");
    });
    read_again(
        &at(repo.path(), runs.path(), "r2"),
        "round 1's findings were edited",
    );
}

#[test]
fn every_round_reads_it_all_when_asked_to_and_a_period_waits_for_the_next_commit() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let every = |n: u32, name: &str| StartOptions {
        full_every: n,
        ..at(repo.path(), runs.path(), name)
    };
    clean_round(&every(3, "r1"));
    read_again(&every(1, "asked"), "fullEvery=1");
    commit(repo.path(), "src/lib.rs", FIXED);
    clean_round(&every(3, "r2"));
    // Round 3 is the period's, and nothing changed: it waits, and no round is counted.
    ended_at_once(&step::start(&every(3, "r3")).unwrap());
    ended_at_once(&step::start(&every(3, "r4")).unwrap());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 3 }\n");
    let s = read_again(&every(3, "r5"), "every 3th round");
    assert_eq!(s["round"], json!(3), "{s}");
}

/// Drives the run in `run` to its end, its errors lens never answering.
fn with_a_dead_lens(run: &Path, mut s: Value) -> Value {
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in common::ids(&s) {
            let a = if id.starts_with("scout-") {
                common::scout("small", &["errors"])
            } else if id.contains("-errors-") {
                continue;
            } else {
                let lens = id.strip_prefix("lens-rust-").unwrap();
                common::lens(lens.split('-').next().unwrap(), &[])
            };
            answers.insert(id, a);
        }
        s = common::submit(run, Value::Object(answers));
    }
    s
}

/// Starts the run `asked`, stops it on a limit, and drives it on to its end after a resume, or a
/// plain submit.
fn stopped_and_resumed(asked: &StartOptions, resume: bool) {
    step::start(asked).unwrap();
    let limit = step::Said {
        limit: Some("You've hit your limit"),
        ..step::Said::default()
    };
    step::submit_with(&asked.run_dir, None, &limit).unwrap();
    let on = step::Said {
        resume,
        ..step::Said::default()
    };
    let s = step::submit_with(&asked.run_dir, None, &on).unwrap();
    drive(&asked.run_dir, s, &[]);
}

/// A round resumed after a stop may have been read by another host, model or version of craft than
/// the one it was started by: neither it nor a round of fixes after or before it answers a run.
#[test]
fn a_round_stopped_and_resumed_is_read_again() {
    for (resume, first) in [(true, true), (false, false)] {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        let start = |name: &str| at(repo.path(), runs.path(), name);
        if first {
            stopped_and_resumed(&start("r1"), resume);
            read_again(&start("again"), RESUMED);
        } else {
            clean_round(&start("r1"));
        }
        commit(repo.path(), "src/lib.rs", FIXED);
        if first {
            clean_round(&start("r2"));
        } else {
            stopped_and_resumed(&start("r2"), resume);
        }
        let whole = start("r3");
        let s = read_again(&whole, RESUMED);
        drive(&whole.run_dir, s, &[]);
        ended_at_once(&step::start(&start("r4")).unwrap());
    }
}

const RESUMED: &str = "a round of the branch was stopped and resumed";

/// A round stopped over the fixes, or finished without a verdict, leaves what the rounds before it
/// covered to the round that reads its commits again.
#[test]
fn an_unfinished_round_keeps_what_the_ones_before_it_covered() {
    for stopped in [true, false] {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        clean_round(&at(repo.path(), runs.path(), "r1"));
        commit(repo.path(), "src/lib.rs", FIXED);
        let r2 = runs.path().join("r2");
        let mut s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
        if stopped {
            let said = step::Said {
                limit: Some("You've hit your limit"),
                ..step::Said::default()
            };
            step::submit_with(&r2, None, &said).unwrap();
        } else {
            s = with_a_dead_lens(&r2, s);
            assert!(s["verdict"].as_str().unwrap().contains("INCOMPLETE"), "{s}");
        }
        assert_eq!(link_of(&r2)["incomplete"], json!(true), "{s}");
        clean_round(&at(repo.path(), runs.path(), "r3"));
        ended_at_once(&step::start(&at(repo.path(), runs.path(), "r4")).unwrap());
    }
}
