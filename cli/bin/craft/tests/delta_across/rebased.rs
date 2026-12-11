//! `craft review delta-base` prints the base the lenses start from — the merge-base of the given
//! commit and `HEAD` — when the two differ: a branch rebased since its review, a trunk that moved
//! on, and a fallback across a merge.

use std::path::Path;

use super::{delta_base, delta_base_on, git, merged_after_review, old_git, write};

/// A branch reviewed at its first commit, then rebased onto a `main` that moved on, with one fix
/// on top. The reviewed commit, no ancestor of `HEAD` any more, and the commit `main` stands at.
fn rebased_after_review(code: &Path) -> (String, String) {
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(code, &["init", "-q", "-b", "main"]);
    write(code, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "init"]);
    git(code, &["checkout", "-qb", "feat"]);
    write(code, "src/feat.rs", "pub fn g() -> u8 { 1 }\n");
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "feat: g"]);
    let reviewed = git(code, &["rev-parse", "HEAD"]);
    git(code, &["checkout", "-q", "main"]);
    write(code, "src/main_only.rs", "pub fn m() {}\n");
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "chore: main moves on"]);
    let main = git(code, &["rev-parse", "HEAD"]);
    git(code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(code, &["checkout", "-q", "feat"]);
    git(code, &["rebase", "-q", "main"]);
    write(code, "src/feat.rs", "pub fn g() -> u8 { 2 }\n");
    git(code, &["commit", "-qam", "fix: two"]);
    (reviewed, main)
}

#[test]
fn after_a_rebase_it_prints_the_merge_base_the_lenses_read_from() {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    let (reviewed, _) = rebased_after_review(&code);
    let meet = git(&code, &["merge-base", &reviewed, "HEAD"]);
    assert_ne!(
        meet, reviewed,
        "the rebase set the reviewed commit off the branch"
    );
    let said = delta_base(&code, &reviewed);
    assert_eq!(
        said,
        serde_json::json!({ "base": meet, "reviewed": reviewed, "seams": [] })
    );
    // The brief's diff from it is the one `git diff --merge-base` gives the lenses.
    let base = said["base"].as_str().unwrap();
    let brief = git(&code, &["diff", "--name-only", base, "HEAD"]);
    let lenses = git(
        &code,
        &["diff", "--name-only", "--merge-base", &reviewed, "HEAD"],
    );
    assert_eq!(brief, lenses);
    assert_eq!(brief, "src/feat.rs\nsrc/main_only.rs");
}

#[test]
fn a_ref_the_trunk_moved_past_is_printed_as_where_it_meets_head() {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    let (_, main) = rebased_after_review(&code);
    // `main` moves on again after the rebase: the branch does not hold its tip.
    git(&code, &["checkout", "-q", "main"]);
    write(&code, "src/later.rs", "pub fn l() {}\n");
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "chore: later"]);
    git(&code, &["checkout", "-q", "feat"]);
    let said = delta_base(&code, "main");
    assert_eq!(said["base"], main.as_str());
    assert_eq!(said["reviewed"], "main");
}

#[test]
fn a_fallback_across_a_merge_prints_the_merge_base_it_reads_from() {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    let (reviewed, _) = merged_after_review(&code);
    // Named by a ref, not by the commit the lenses read from.
    git(&code, &["tag", "reviewed", &reviewed]);
    let path = old_git(tmp.path());
    let said = delta_base_on(&code, "reviewed", Some(&path));
    assert!(
        said["fallback"].as_str().unwrap().contains("2.38"),
        "{said}"
    );
    let meet = git(&code, &["merge-base", &reviewed, "HEAD"]);
    assert_eq!(meet, reviewed);
    assert_eq!(said["base"], meet.as_str());
    assert_eq!(said["reviewed"], "reviewed");
}
