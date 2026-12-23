//! After an INCOMPLETE round, a lens it finished is told of what changed for it though the file's own
//! text did not, or though the file left the range (realm @nick/craft, node #1058).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::after_incomplete::{
    LENSES, branch, drive, incomplete, lenses, names, only, past_scout, prompt, whole,
};
use common::git;
use common::rounds::{at, commit, report};
use serde_json::{Value, json};

/// The lenses round 1 finished.
const FINISHED: [&str; 3] = ["correctness", "intent", "tests"];

fn head(done: &Value) -> String {
    done["head"].as_str().unwrap().to_owned()
}

/// [`commit`] of a file git may not know yet.
fn add(repo: &Path, file: &str, text: &str) {
    std::fs::write(repo.join(file), text).unwrap();
    git(repo, &["add", file]);
    git(repo, &["commit", "-qm", "change"]);
}

/// The trunk writes `text` to `file` and the branch merges it, keeping its own side of a conflict.
fn merge_trunk(repo: &Path, file: &str, text: &str) {
    git(repo, &["checkout", "-q", "-b", "trunk", "origin/main"]);
    add(repo, file, text);
    git(repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(repo, &["checkout", "-q", "main"]);
    git(repo, &["merge", "-q", "--no-edit", "-X", "ours", "trunk"]);
}

/// The merge leaves the file as round 1 read it, and the range now undoes the trunk's fix; a later
/// fix of the same file would show its own lines alone.
#[test]
fn a_merge_that_drops_the_trunk_s_side_of_a_file_is_read_whole() {
    for fix in [None, Some("pub fn f() -> u8 { 4 }\n")] {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        incomplete(repo.path(), runs.path(), |_| ());
        merge_trunk(repo.path(), "src/lib.rs", "pub fn trunk_fix() {}\n");
        if let Some(text) = fix {
            commit(repo.path(), "src/lib.rs", text);
        }
        let asked = at(repo.path(), runs.path(), "r2");
        let s = past_scout(&asked);
        assert_eq!(names(&s), LENSES, "{fix:?}");
        for (_, p) in lenses(&s) {
            whole(&p);
        }
        let done = drive(&asked.run_dir, s, &[], &[]);
        assert_eq!(done["lensScope"], json!("full"), "no lens was narrowed");
        let said = report(&done);
        assert!(!said.contains("Not sent"), "{said}");
    }
}

#[test]
fn a_merge_that_leaves_a_lens_s_files_alone_does_not_send_it_again() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    incomplete(repo.path(), runs.path(), |_| ());
    merge_trunk(repo.path(), "src/trunk.rs", "pub fn t() {}\n");
    let s = past_scout(&at(repo.path(), runs.path(), "r2"));
    assert_eq!(names(&s), ["errors"], "{s}");
}

/// The rest of the change may have rested on what the fix took back.
#[test]
fn a_file_restored_to_its_base_is_shown_to_the_finished_lenses() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    git(
        repo.path(),
        &["checkout", "-q", "origin/main", "--", "src/other.rs"],
    );
    git(repo.path(), &["commit", "-qm", "fix: undo"]);
    let s = past_scout(&at(repo.path(), runs.path(), "r2"));
    assert_eq!(names(&s), LENSES, "{s}");
    whole(&prompt(&s, "errors"));
    for name in FINISHED {
        only(&prompt(&s, name), &r1, "src/other.rs");
    }
}

#[test]
fn an_added_file_deleted_beside_an_edit_is_shown_to_the_finished_lenses() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    add(repo.path(), "src/new.rs", "pub fn guard() {}\n");
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    git(repo.path(), &["rm", "-q", "src/new.rs"]);
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 7 }\n");
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    for name in FINISHED {
        let p = prompt(&s, name);
        only(&p, &r1, "src/other.rs");
        only(&p, &r1, "src/new.rs");
        assert!(!p.contains("src/lib.rs"), "{name}: {p}");
    }
    let done = drive(&asked.run_dir, s, &[], &[]);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    let said = report(&done);
    assert!(
        !said.contains("holds no blob"),
        "a deleted file is no gap: {said}"
    );
}

/// A round some lens of which read less than its range is no full review, whatever its range is.
#[test]
fn a_narrowed_round_is_recorded_as_a_delta() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = incomplete(repo.path(), runs.path(), |_| ());
    assert_eq!(r1["lensScope"], json!("full"), "{r1}");
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    assert_eq!(s["lensScope"], json!("delta"), "{s}");
    let done = drive(&asked.run_dir, s, &[], &[]);
    assert_eq!(done["lensScope"], json!("delta"), "{done}");
    let said = report(&done);
    assert!(
        !said.contains("its lenses reviewed the whole diff again"),
        "{said}"
    );
    assert!(!said.contains("so the whole diff is read again"), "{said}");
}
