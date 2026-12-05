use std::cell::Cell;

use craft_store::git::Probe;

use super::{linked, merged_repo};
use crate::memory::anchor::Repo;
use crate::memory::history::{History, of, tags_once_slow};
use crate::memory::priors::scope_check_in;

/// [`of`] over the fixture with `run` answering every bounded probe, in the repository its scope
/// check ran in when `shared`, else in one that has looked up no merge.
fn probed_in(shared: bool, run: &dyn Fn(&[&str]) -> Probe) -> History {
    let (t, _) = merged_repo();
    let d = linked("owner/repo", 5);
    let checked = Repo::new(t.path());
    let scope = scope_check_in(&checked, &[&d], "2026-06-01");
    let fresh = Repo::new(t.path());
    of(
        if shared { &checked } else { &fresh },
        &d,
        &scope,
        false,
        run,
    )
}

/// [`probed_in`] in the repository its scope check ran in.
fn probed(run: &dyn Fn(&[&str]) -> Probe) -> History {
    probed_in(true, run)
}

#[test]
fn a_tag_lookup_that_times_out_shows_nothing() {
    let h = probed(&|args: &[&str]| {
        if args.first() == Some(&"tag") {
            Probe::TimedOut
        } else {
            Probe::Said("2026-05-02".into())
        }
    });
    assert_eq!(h, History::unknown("`git tag --contains` timed out"));
}

#[test]
fn a_tag_lookup_or_a_dating_that_fails_shows_nothing() {
    let tags = probed(&|args: &[&str]| {
        if args.first() == Some(&"tag") {
            Probe::Failed
        } else {
            Probe::Said("2026-05-02".into())
        }
    });
    assert_eq!(tags, History::unknown("git failed listing the tags"));
    let dated = probed(&|_: &[&str]| Probe::TimedOut);
    assert_eq!(dated, History::unknown("git could not date the merge"));
}

#[test]
fn once_a_tag_lookup_timed_out_the_rest_are_not_run() {
    let calls = Cell::new(0);
    let slow = |args: &[&str]| {
        calls.set(calls.get() + 1);
        if args.first() == Some(&"tag") {
            Probe::TimedOut
        } else {
            Probe::Said("x".into())
        }
    };
    let gave_up = Cell::new(false);
    let run = tags_once_slow(&slow, &gave_up);
    assert_eq!(run(&["log"]), Probe::Said("x".into()));
    assert!(!gave_up.get());
    assert_eq!(run(&["tag", "--contains", "c"]), Probe::TimedOut);
    assert_eq!(run(&["tag", "--contains", "d"]), Probe::TimedOut);
    assert_eq!(run(&["log"]), Probe::Said("x".into()));
    assert_eq!(calls.get(), 3);
}

#[test]
fn only_a_tag_lookup_that_timed_out_gives_the_tags_up() {
    let answer = |args: &[&str]| {
        if args.first() == Some(&"tag") {
            Probe::Said("v1".into())
        } else {
            Probe::TimedOut
        }
    };
    let gave_up = Cell::new(false);
    let run = tags_once_slow(&answer, &gave_up);
    assert_eq!(run(&["log"]), Probe::TimedOut);
    assert_eq!(run(&["tag", "--contains", "c"]), Probe::Said("v1".into()));
    assert!(!gave_up.get());
}

#[test]
fn the_merge_the_scope_check_found_is_not_looked_up_again() {
    let (t, merge) = merged_repo();
    let d = linked("owner/repo", 5);
    let checked = Repo::new(t.path());
    let scope = scope_check_in(&checked, &[&d], "2026-06-01");
    // Only the merge's own commit is dated and has its tags listed: a swapped merge reads nothing.
    let run = |args: &[&str]| match args {
        ["log", "-1", "--format=%cs", c] if *c == merge => Probe::Said("2026-05-02".into()),
        ["tag", "--contains", c, ..] if *c == merge => Probe::Said(String::new()),
        _ => Probe::Failed,
    };
    let h = of(&checked, &d, &scope, false, &run);
    assert!(
        h.known && h.line.contains("PR #5 merged 2026-05-02"),
        "{h:?}"
    );
}

#[test]
fn a_merge_no_scope_check_found_is_read_by_a_bounded_probe() {
    let read = probed_in(false, &|args: &[&str]| match args.first() {
        Some(&"log") if args.contains(&"--first-parent") => {
            Probe::Said("abc123 Merge pull request #5 from owner/feat5".into())
        }
        Some(&"tag") => Probe::Said(String::new()),
        _ => Probe::Said("2026-05-02".into()),
    });
    assert!(read.line.contains("PR #5 merged 2026-05-02"), "{read:?}");
    let slow = probed_in(false, &|_: &[&str]| Probe::TimedOut);
    assert_eq!(slow, History::unknown("git timed out reading the trunk"));
    let failed = probed_in(false, &|_: &[&str]| Probe::Failed);
    assert_eq!(failed, History::unknown("git failed reading the trunk"));
}
