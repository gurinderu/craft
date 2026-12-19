//! Integration tests for `resolve_scope` on `--delta --base` with whole-branch target refs vs
//! narrow delta commits across trunk merges.

mod common;

use common::rounds::{at, drive, repo};
use common::{assert_contains_all, ids, prompt_of, scout, submit};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

#[expect(clippy::unwrap_used, reason = "test helper fails loudly")]
fn commit_msg(repo: &std::path::Path, file: &str, text: &str, msg: &str) -> String {
    std::fs::write(repo.join(file), text).unwrap();
    common::git(repo, &["commit", "-qam", msg]);
    craft_review::git::commit_of(repo, "HEAD").unwrap()
}

#[expect(clippy::unwrap_used, reason = "test helper fails loudly")]
fn merge_trunk_commit(repo: &std::path::Path, file: &str, text: &str, msg: &str) {
    let branch = craft_review::git::branch(repo).unwrap();
    common::git(repo, &["checkout", "-q", "--detach", "origin/main"]);
    std::fs::write(repo.join(file), text).unwrap();
    common::git(repo, &["add", "."]);
    common::git(repo, &["commit", "-qm", msg]);
    common::git(repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    common::git(repo, &["checkout", "-q", &branch]);
    common::git(
        repo,
        &["merge", "-q", "--no-ff", "-m", "merge main", "origin/main"],
    );
}

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test helper fails loudly"
)]
fn drive_clean_with_recall(run: &std::path::Path, mut s: Value) -> Value {
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in ids(&s) {
            let a = if id == "memory-recall" {
                json!({"backend": "repo", "why": "none", "decisions": [], "rules": []})
            } else if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else if let Some(rest) = id.strip_prefix("lens-rust-") {
                common::lens(rest.split('-').next().unwrap(), &[])
            } else {
                assert!(id.starts_with("dedup-"), "unexpected task {id}");
                json!({"groups": []})
            };
            answers.insert(id, a);
        }
        s = submit(run, Value::Object(answers));
    }
    s
}

/// `--delta --base origin/main` after a trunk merge targets a whole branch, NOT a narrow delta
/// commit, so `resolve_scope` preserves whole-branch `chain.base`, `spec`, and `memory-recall`.
#[test]
fn delta_with_explicit_target_branch_base_keeps_whole_branch_scope_after_trunk_merge() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    drive(&r1, s1, &[]);

    merge_trunk_commit(
        repo.path(),
        "src/trunk_only.rs",
        "pub fn t() {}\n",
        "chore: trunk advance",
    );
    commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "fix: add g",
    );

    let r2 = runs.path().join("r2");
    let s2 = step::start(&StartOptions {
        base: Some("origin/main".into()),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let state2 = craft_review::state::load(&r2).unwrap();
    assert_eq!(state2.chain.base, "origin/main");
    assert_contains_all(
        &state2.context.spec,
        &["feat: add f, which never fails", "fix: add g"],
    );
    assert!(!state2.context.spec.contains("chore: trunk advance"));
    let recall2 = s2["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert_contains_all(&prompt_of(recall2), &["- src/lib.rs", "- src/other.rs"]);
    assert!(!prompt_of(recall2).contains("src/trunk_only.rs"));
}

/// Both `ReScope::First` with `--delta --base <commit>` and `ReScope::Fixes` with an older
/// `--delta --base <earlier-commit>` refresh `spec` and `memory-recall` from the post-`open::across`
/// diff so merged trunk commits/files never leak.
#[test]
fn first_and_narrower_fixes_delta_base_strip_merged_trunk_from_spec_and_recall() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    // Round 1 finishes at c1; c2 finishes Round 2.
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let c1 = drive(&r1, s1, &[])["head"].as_str().unwrap().to_owned();

    let c2 = commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "feat: commit c2",
    );
    let r2 = runs.path().join("r2");
    let s2 = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    drive(&r2, s2, &[]);

    merge_trunk_commit(
        repo.path(),
        "src/trunk_only.rs",
        "pub fn t() {}\n",
        "chore: unrelated trunk merge",
    );
    commit_msg(
        repo.path(),
        "src/lib.rs",
        "pub fn f() -> u8 { 3 }\n",
        "fix: commit c3",
    );

    // Case 1: ReScope::Fixes with older `--delta --base c1` (prior.read_from() == c2 > c1).
    let r3 = runs.path().join("r3");
    let s3 = step::start(&StartOptions {
        base: Some(c1),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    let state3 = craft_review::state::load(&r3).unwrap();
    assert_eq!(state3.diff.base, c2);
    assert_eq!(state3.chain.base, c2);
    assert!(!state3.context.spec.contains("chore: unrelated trunk merge"));
    let recall3 = s3["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert!(!prompt_of(recall3).contains("src/trunk_only.rs"));
    drive_clean_with_recall(&r3, s3);

    // Case 2: ReScope::First with `--fresh --delta --base <c2>` in an empty runs dir (no prior).
    let fresh_runs = tempfile::tempdir().unwrap();
    let r_first = fresh_runs.path().join("r1");
    let s_first = step::start(&StartOptions {
        base: Some(c2),
        delta: true,
        fresh: true,
        recall: true,
        ..at(repo.path(), fresh_runs.path(), "r1")
    })
    .unwrap();
    let state_first = craft_review::state::load(&r_first).unwrap();
    assert_eq!(
        state_first.context.re_review,
        craft_review::prompts::ReScope::First
    );
    assert!(
        state_first
            .diff
            .across
            .as_ref()
            .is_some_and(|a| !a.synthetic.is_empty())
    );
    assert!(
        !state_first
            .context
            .spec
            .contains("chore: unrelated trunk merge")
    );
    let recall_first = s_first["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert!(!prompt_of(recall_first).contains("src/trunk_only.rs"));
}
