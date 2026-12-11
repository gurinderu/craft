//! Which reads of the change go across a trunk merge (realm @nick/craft, node #923): a delta
//! round's first read and a re-review's fix commits; a re-scan and a first review read whole.

use std::path::Path;

use super::{across, across_note};
use crate::git::{self, tests::git as run};
use crate::prompts::ReScope;

/// A branch reviewed at a commit, `main` merged in after it bringing `main.rs`, then a fix: the
/// reviewed commit.
fn merged_after_review(d: &Path) -> String {
    run(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("lib.rs"), "one\n").unwrap();
    run(d, &["add", "-A"]);
    run(d, &["commit", "-qm", "init"]);
    run(d, &["checkout", "-qb", "feat"]);
    std::fs::write(d.join("lib.rs"), "two\n").unwrap();
    run(d, &["commit", "-qam", "reviewed"]);
    let reviewed = run(d, &["rev-parse", "HEAD"]);
    run(d, &["checkout", "-q", "main"]);
    std::fs::write(d.join("main.rs"), "main\n").unwrap();
    run(d, &["add", "-A"]);
    run(d, &["commit", "-qm", "main"]);
    run(d, &["checkout", "-q", "feat"]);
    run(d, &["merge", "-q", "--no-edit", "main"]);
    std::fs::write(d.join("lib.rs"), "three\n").unwrap();
    run(d, &["commit", "-qam", "fix"]);
    reviewed
}

#[test]
fn only_a_delta_read_is_taken_across_the_merge() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = merged_after_review(d);
    let read = |delta: bool, scope: ReScope| {
        let diff = git::read_diff(d, Some(&reviewed), None).unwrap();
        let mut files = across(d, (delta, scope), diff, None).unwrap().files;
        files.sort();
        files
    };
    let own = vec!["lib.rs".to_owned()];
    let whole = vec!["lib.rs".to_owned(), "main.rs".to_owned()];
    assert_eq!(read(true, ReScope::First), own, "a --delta round's read");
    assert_eq!(
        read(false, ReScope::Fixes),
        own,
        "a re-review's fix commits"
    );
    assert_eq!(read(true, ReScope::Fixes), own);
    assert_eq!(
        read(false, ReScope::First),
        whole,
        "a first review reads whole"
    );
    assert_eq!(read(true, ReScope::Rescan), whole, "a re-scan reads whole");
}

#[test]
fn only_a_delta_that_fell_back_carries_a_degraded_note_naming_the_merge() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = merged_after_review(d);
    let diff = git::read_diff(d, Some(&reviewed), None).unwrap();
    assert_eq!(across_note(&diff), None, "no merge taken out");
    let made = across(d, (true, ReScope::First), diff.clone(), None).unwrap();
    assert_eq!(
        across_note(&made),
        None,
        "a synthetic base is no degradation"
    );
    let old = |_: &Path, _: &str, _: &str| Err::<(String, Vec<String>), _>("too old".to_owned());
    let fell = git::across::read_with(d, diff, None, &old).unwrap();
    let a = fell.across.clone().unwrap();
    let note = across_note(&fell).unwrap();
    assert_eq!(
        note,
        format!(
            "the delta could not be read from a synthetic base (too old): it includes every commit the merge {} of {} brought, not only the branch's own change",
            a.merge, a.parent
        )
    );
}
