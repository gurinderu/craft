//! The lines a finished delta publishes on, read from where it started (realm @nick/craft, node
//! #923): a synthetic base's own lines only, and a base the branch no longer descends from read
//! from where the two meet, as before.

use std::path::Path;

use serde_json::json;

use crate::git::tests::git;
use crate::state::{RunState, STATE_VERSION};

fn write(d: &Path, file: &str, text: &str) {
    std::fs::write(d.join(file), text).unwrap();
}

fn finished(d: &Path, diff: &crate::git::Diff) -> RunState {
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": d.display().to_string(), "base": diff.base, "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": diff, "chain": {"base": diff.base},
        "tracks": [], "light": false, "phase": "done", "tasks": [], "verdict": "Warning",
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap()
}

/// A branch reviewed at a commit; `main` then adds `main.rs`, and the branch merges it and adds a
/// line to `lib.rs`. The reviewed commit.
fn merged(d: &Path) -> String {
    git(d, &["init", "-q", "-b", "main"]);
    write(d, "lib.rs", "a\n");
    git(d, &["add", "-A"]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["checkout", "-qb", "feat"]);
    write(d, "lib.rs", "a\nb\n");
    git(d, &["commit", "-qam", "reviewed"]);
    let reviewed = git(d, &["rev-parse", "HEAD"]);
    git(d, &["checkout", "-q", "main"]);
    write(d, "main.rs", "m\n");
    git(d, &["add", "-A"]);
    git(d, &["commit", "-qm", "main"]);
    git(d, &["checkout", "-q", "feat"]);
    git(d, &["merge", "-q", "--no-edit", "main"]);
    write(d, "lib.rs", "a\nb\nc\n");
    git(d, &["commit", "-qam", "fix"]);
    reviewed
}

#[test]
fn a_delta_across_a_merge_publishes_on_the_branchs_own_lines() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = merged(d);
    let diff = crate::git::read_diff(d, Some(&reviewed), None).unwrap();
    let diff = crate::git::across::read(d, diff, None).unwrap();
    let lines = super::after::lines_at_head(&finished(d, &diff)).unwrap();
    assert!(lines.touches("lib.rs", 3), "{lines:?}");
    assert!(
        !lines.touches("lib.rs", 2),
        "the reviewed line is no change"
    );
    assert!(
        !lines.touches("main.rs", 1),
        "main's file is no change: {lines:?}"
    );
}

#[test]
fn a_base_the_branch_left_is_published_from_where_the_two_meet() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    merged(d);
    // `main` moves on past the branch: read from the base itself, its edit would show as the
    // branch's.
    git(d, &["checkout", "-q", "main"]);
    write(d, "main.rs", "m2\n");
    git(d, &["commit", "-qam", "later"]);
    git(d, &["checkout", "-q", "feat"]);
    let diff = crate::git::read_diff(d, Some("main"), None).unwrap();
    let lines = super::after::lines_at_head(&finished(d, &diff)).unwrap();
    assert!(lines.touches("lib.rs", 3), "{lines:?}");
    assert!(!lines.touches("main.rs", 1), "{lines:?}");
    let old = crate::git::zero_context_between(d, "main", &diff.head, false).unwrap();
    let old = crate::gate::lines::Lines::parse(&old);
    assert!(
        old.touches("main.rs", 1),
        "read from the base itself it would: {old:?}"
    );
}

/// A finding on `file:line`, confirmed by its verifier.
fn on(file: &str, line: u32) -> serde_json::Value {
    json!({"severity": "High", "title": format!("at {file}:{line}"), "file": file, "line": line,
        "why": "w", "fix": "x", "source": "errors", "tier": "confirmed"})
}

#[test]
fn a_delta_across_a_merge_sorts_its_findings_against_the_branchs_own_lines() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = merged(d);
    let diff = crate::git::read_diff(d, Some(&reviewed), None).unwrap();
    let diff = crate::git::across::read(d, diff, None).unwrap();
    assert!(
        diff.across
            .as_ref()
            .is_some_and(|a| !a.synthetic.is_empty()),
        "{diff:?}"
    );
    let mut run = finished(d, &diff);
    run.settled = vec![on("lib.rs", 3), on("lib.rs", 2), on("main.rs", 1)];
    run.publish.asked = true;
    super::settle(&mut run);
    let sorting = run.publish.sorting.unwrap();
    assert_eq!(sorting.note, "", "the lines were read");
    let posted: Vec<(&str, Option<u32>)> = sorting
        .defects
        .iter()
        .map(|d| (d.file.as_str(), d.line))
        .collect();
    assert_eq!(posted, [("lib.rs", Some(3))], "{sorting:?}");
    let doubtful: Vec<&serde_json::Value> =
        sorting.doubtful.iter().map(|d| &d.0["title"]).collect();
    assert_eq!(doubtful, [&json!("at lib.rs:2"), &json!("at main.rs:1")]);
    for (_, why) in &sorting.doubtful {
        assert_eq!(why, &[super::sort::OUTSIDE_REASON.to_owned()], "{why:?}");
    }
}
