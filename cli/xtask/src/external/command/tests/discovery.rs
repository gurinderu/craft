//! Which runs are the PR's: a fork's head branch is matched by commit only (issue #584), and a checkout whose
//! remotes cannot be read is skipped with its reason (issue #597).

use std::cell::RefCell;
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::{base, comments, go, pr_view, store};
use crate::external::fixtures::sha;

/// The store, plus a run of this repository on the PR's branch name at a commit that is not the PR's, and a run
/// of a checkout that is gone.
fn store_with_branch_only_run(dir: &Path) -> String {
    let runs = store(dir);
    let rec = |ts: &str, project: &str, head: &str| {
        format!(
            r#"{{"name":"review","ts":"{ts}","project":"{project}","branch":"feat/x","head":"{head}","ledger":[]}}"#
        )
    };
    let write = |ts: &str, text: String| {
        fs::write(Path::new(&runs).join(format!("{ts}-review.json")), text).unwrap();
    };
    write(
        "2026-10-03T00-00-00Z",
        rec("2026-10-03T00-00-00Z", "/work/repo", &"f".repeat(40)),
    );
    write(
        "2026-10-04T00-00-00Z",
        rec("2026-10-04T00-00-00Z", "/work/gone", &sha(2)),
    );
    runs
}

fn fork(view: &mut Value) {
    view["headRepositoryOwner"] = json!({ "login": "someone" });
    view["isCrossRepository"] = json!(true);
}

#[test]
fn a_fork_prs_runs_are_those_at_its_commits_and_the_report_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store_with_branch_only_run(dir.path());
    let mut view = pr_view();
    let same = go(
        &base(&runs),
        &comments(),
        &view,
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(same.code, 0, "{}", same.err);
    assert!(same.out.contains(" runs=2\n"), "{}", same.out);
    assert!(!same.out.contains("by commit only"), "{}", same.out);
    fork(&mut view);
    let r = go(
        &base(&runs),
        &comments(),
        &view,
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.contains(" runs=1\n"), "{}", r.out);
    assert!(
        r.out.contains(
            "\nhead branch feat/x is someone/repo's, not example/repo's: runs matched by commit only\n"
        ),
        "{}",
        r.out
    );
}

#[test]
fn a_checkout_whose_remotes_cannot_be_read_is_named_on_stderr_and_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let runs = store_with_branch_only_run(dir.path());
    let r = go(
        &base(&runs),
        &comments(),
        &pr_view(),
        &RefCell::default(),
        dir.path(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(r.err, "skipped project /work/gone: the checkout is gone\n");
    assert!(r.out.starts_with("projects: /work/repo\n"), "{}", r.out);
}
