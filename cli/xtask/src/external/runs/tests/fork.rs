//! A PR whose head branch lives in another repository (a fork): a local run on a branch of the same short name is
//! not the PR's unless it ran at one of the PR's commits (issue #584).

use serde_json::json;

use super::{rec, view};
use crate::external::fixtures::{obj, sha};
use crate::external::github::PrView;
use crate::external::runs::branch_runs;

fn heads(branch_ok: bool) -> Vec<String> {
    let records = [
        rec(
            "2026-10-01T00-00-00Z",
            0,
            &json!({ "head": "f".repeat(40) }),
        ),
        rec("2026-10-02T00-00-00Z", 1, &json!({ "branch": "other" })),
    ];
    branch_runs(&records, &view(), &["/work/repo".to_owned()], branch_ok)
        .into_iter()
        .map(|r| r.head.unwrap_or_default())
        .collect()
}

#[test]
fn without_head_repository_identity_only_a_run_at_a_pr_commit_is_the_prs() {
    assert_eq!(heads(false), [sha(2)]);
    assert_eq!(heads(true), ["f".repeat(40), sha(2)]);
}

fn view_of(over: &serde_json::Value) -> PrView {
    let mut base = json!({
        "headRefName": "feat/x",
        "headRepository": { "name": "Repo" },
        "headRepositoryOwner": { "login": "Example" },
        "isCrossRepository": false,
    });
    for (k, v) in over.as_object().unwrap() {
        base[k] = v.clone();
    }
    PrView::read(&obj(&base))
}

#[test]
fn the_head_branch_is_the_repositorys_own_only_when_gh_names_that_repository_and_no_fork() {
    assert!(view_of(&json!({})).head_in("example/repo"));
    assert_eq!(
        view_of(&json!({})).head_repo.as_deref(),
        Some("example/repo")
    );
    for over in [
        json!({ "headRepositoryOwner": { "login": "someone" }, "isCrossRepository": true }),
        json!({ "isCrossRepository": true }),
        json!({ "headRepository": null }),
        json!({ "headRepositoryOwner": null }),
        json!({ "headRepository": { "name": "other" } }),
    ] {
        assert!(!view_of(&over).head_in("example/repo"), "{over}");
    }
    assert!(!PrView::default().head_in("example/repo"));
}
