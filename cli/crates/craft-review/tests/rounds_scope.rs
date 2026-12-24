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
    assert_contains_all(&state3.context.spec, &["fix: commit c3"]);
    assert!(!state3.context.spec.contains("chore: unrelated trunk merge"));
    assert!(!state3.context.spec.contains("feat: commit c2"));
    let recall3 = s3["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    let recall3_prompt = prompt_of(recall3);
    assert_contains_all(&recall3_prompt, &["- src/lib.rs"]);
    assert!(!recall3_prompt.contains("src/trunk_only.rs"));
    assert!(!recall3_prompt.contains("- src/other.rs"));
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
    assert_contains_all(&state_first.context.spec, &["fix: commit c3"]);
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
    let recall_first_prompt = prompt_of(recall_first);
    assert_contains_all(&recall_first_prompt, &["- src/lib.rs"]);
    assert!(!recall_first_prompt.contains("src/trunk_only.rs"));
}

/// Sets up `target_ref` (`full_ref`) ahead of `origin/main`, branches `feat` tracking it, runs
/// Round 1, then advances and merges `target_ref` and commits `src/other.rs` on `feat`.
#[expect(clippy::unwrap_used, reason = "test helper fails loudly")]
fn setup_release_branch(
    repo: &std::path::Path,
    runs: &std::path::Path,
    target_ref: &str,
    full_ref: &str,
) {
    common::git(repo, &["checkout", "-q", "--detach", "origin/main"]);
    std::fs::write(repo.join("src/release_base.rs"), "pub fn r0() {}\n").unwrap();
    common::git(repo, &["add", "."]);
    common::git(repo, &["commit", "-qm", "chore: release base"]);
    common::git(repo, &["update-ref", full_ref, "HEAD"]);
    common::git(repo, &["checkout", "-qb", "feat", "--track", target_ref]);
    assert_eq!(
        craft_review::git::symbolic_full_name(repo, "@{upstream}").as_deref(),
        Some(full_ref),
        "feat must track {target_ref} so @{{upstream}} resolves to the target branch"
    );
    commit_msg(
        repo,
        "src/lib.rs",
        "pub fn f() -> u8 { 10 }\n",
        "feat: branch commit 1",
    );
    let r1 = runs.join("r1");
    let s1 = step::start(&StartOptions {
        base: Some(target_ref.into()),
        ..at(repo, runs, "r1")
    })
    .unwrap();
    drive(&r1, s1, &[]);

    common::git(repo, &["checkout", "-q", "--detach", target_ref]);
    std::fs::write(repo.join("src/release_only.rs"), "pub fn r1() {}\n").unwrap();
    common::git(repo, &["add", "."]);
    common::git(repo, &["commit", "-qm", "chore: release D1"]);
    common::git(repo, &["update-ref", full_ref, "HEAD"]);
    common::git(repo, &["checkout", "-q", "feat"]);
    common::git(
        repo,
        &["merge", "-q", "--no-ff", "-m", "merge release", target_ref],
    );
    commit_msg(
        repo,
        "src/other.rs",
        "pub fn g() -> u8 { 11 }\n",
        "fix: branch commit 2",
    );
}

#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "test helper fails loudly"
)]
fn assert_release_target_keeps_scope(
    repo: &std::path::Path,
    runs: &std::path::Path,
    target_ref: &str,
) {
    // Fixes with `--delta --base <target_ref>`: must keep `<target_ref>` and not leak D1.
    let r2 = runs.join("r2");
    let s2 = step::start(&StartOptions {
        base: Some(target_ref.into()),
        delta: true,
        recall: true,
        ..at(repo, runs, "r2")
    })
    .unwrap();
    let state2 = craft_review::state::load(&r2).unwrap();
    assert_eq!(
        state2.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(state2.chain.base, target_ref);
    assert_contains_all(
        &state2.context.spec,
        &["feat: branch commit 1", "fix: branch commit 2"],
    );
    assert!(!state2.context.spec.contains("chore: release D1"));
    let recall2 = s2["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert_contains_all(&prompt_of(recall2), &["- src/lib.rs", "- src/other.rs"]);
    assert!(!prompt_of(recall2).contains("src/release_only.rs"));

    // Rescan (`full_every: 2`) with `--delta --base <target_ref>`: must NOT hijack to origin/main.
    let r2_rescan = runs.join("r2-rescan");
    step::start(&StartOptions {
        base: Some(target_ref.into()),
        delta: true,
        full_every: 2,
        ..at(repo, runs, "r2-rescan")
    })
    .unwrap();
    let state_rescan = craft_review::state::load(&r2_rescan).unwrap();
    assert_eq!(
        state_rescan.context.re_review,
        craft_review::prompts::ReScope::Rescan
    );
    assert!(state_rescan.light, "a delta's periodic re-read runs light");
    assert_eq!(state_rescan.diff.base, target_ref);
    assert_eq!(state_rescan.chain.base, target_ref);
    assert!(
        !state_rescan
            .diff
            .files
            .iter()
            .any(|f| f == "src/release_base.rs")
    );
}

/// A tracked non-trunk remote target branch (`origin/release`, where `feat`'s `@{upstream}` is
/// `refs/remotes/origin/release`) is recognized by `is_other_branch_ref` even though
/// `at_or_before_trunk` is false: `Fixes` preserves whole-branch `origin/release` scope without
/// leaking release commits, and `Rescan` keeps `origin/release` instead of hijacking to
/// `origin/main`.
#[test]
fn non_trunk_target_branch_ref_keeps_whole_branch_scope_and_rescan_target() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    common::git(
        repo.path(),
        &[
            "remote",
            "add",
            "origin",
            "https://example.invalid/repo.git",
        ],
    );
    setup_release_branch(
        repo.path(),
        runs.path(),
        "origin/release",
        "refs/remotes/origin/release",
    );
    assert_release_target_keeps_scope(repo.path(), runs.path(), "origin/release");
}

/// A local non-current target branch (`refs/heads/release`) is recognized by `is_other_branch_ref`
/// even when tracked as `@{upstream}`: `Fixes` preserves whole-branch `release` scope and `Rescan`
/// keeps `release` instead of hijacking to `origin/main`.
#[test]
fn local_non_current_target_branch_keeps_whole_branch_scope_and_rescan_target() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    setup_release_branch(repo.path(), runs.path(), "release", "refs/heads/release");
    assert_release_target_keeps_scope(repo.path(), runs.path(), "release");
}

/// Passing a raw 40-char trunk commit SHA to `--delta --base` on a chained `ReScope::Fixes` round
/// exercises `at_or_before_trunk` without `is_other_branch_ref`: preserves whole-branch scope.
#[test]
fn raw_trunk_commit_sha_keeps_whole_branch_scope_on_fixes() {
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
    let trunk_sha = craft_review::git::commit_of(repo.path(), "origin/main").unwrap();
    commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "fix: add g",
    );

    let r2 = runs.path().join("r2");
    let s2 = step::start(&StartOptions {
        base: Some(trunk_sha.clone()),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let state2 = craft_review::state::load(&r2).unwrap();
    assert_eq!(
        state2.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(state2.chain.base, trunk_sha);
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

/// Passing a strict-ancestor trunk SHA (`<trunk_sha>~1`) to `--delta --base` pins
/// `at_or_before_trunk`'s ancestor check (`holds`, not `==`) without `is_other_branch_ref`:
/// both `Fixes` and `Rescan` keep whole-branch scope anchored at `<trunk_sha>~1`.
#[test]
fn strict_ancestor_trunk_sha_keeps_whole_branch_scope_on_fixes_and_rescan() {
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
    let trunk_sha = craft_review::git::commit_of(repo.path(), "origin/main").unwrap();
    let ancestor_sha =
        craft_review::git::commit_of(repo.path(), &format!("{trunk_sha}~1")).unwrap();
    assert_ne!(ancestor_sha, trunk_sha);
    commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "fix: add g",
    );

    let r2 = runs.path().join("r2");
    let s2 = step::start(&StartOptions {
        base: Some(ancestor_sha.clone()),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let state2 = craft_review::state::load(&r2).unwrap();
    assert_eq!(
        state2.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(state2.chain.base, ancestor_sha);
    assert_contains_all(
        &state2.context.spec,
        &["feat: add f, which never fails", "fix: add g"],
    );
    let recall2 = s2["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert_contains_all(&prompt_of(recall2), &["- src/lib.rs", "- src/other.rs"]);

    let r2_rescan = runs.path().join("r2-rescan");
    step::start(&StartOptions {
        base: Some(ancestor_sha.clone()),
        delta: true,
        full_every: 2,
        ..at(repo.path(), runs.path(), "r2-rescan")
    })
    .unwrap();
    let state_rescan = craft_review::state::load(&r2_rescan).unwrap();
    assert_eq!(
        state_rescan.context.re_review,
        craft_review::prompts::ReScope::Rescan
    );
    assert_eq!(state_rescan.diff.base, ancestor_sha);
    assert_eq!(state_rescan.chain.base, ancestor_sha);
}

/// Passing `HEAD`, the current branch name, `origin/<current-branch>`, or a checkpoint branch
/// matching `prior.read_from()` to `--delta --base` strips merged trunk commits from `spec` and
/// `memory-recall` (and self-refs also update `chain.base` to the canonical `diff.base`).
#[test]
fn self_refs_and_checkpoint_branch_strip_merged_trunk_on_delta_fixes() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    common::git(repo.path(), &["checkout", "-qb", "feat"]);
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let c1 = drive(&r1, s1, &[])["head"].as_str().unwrap().to_owned();

    // Point a checkpoint branch `r1-base` and remote-tracking `origin/feat` at `c1`.
    common::git(repo.path(), &["branch", "r1-base", &c1]);
    common::git(
        repo.path(),
        &["update-ref", "refs/remotes/origin/feat", &c1],
    );

    merge_trunk_commit(
        repo.path(),
        "src/trunk_only.rs",
        "pub fn t() {}\n",
        "chore: unrelated trunk",
    );
    commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 4 }\n",
        "fix: after merge",
    );

    for (name, base_ref, aligns_chain) in [
        ("head", "HEAD", true),
        ("branch", "feat", true),
        ("remote-self", "origin/feat", true),
        ("checkpoint", "r1-base", false),
    ] {
        let dir = runs.path().join(name);
        let step_out = step::start(&StartOptions {
            base: Some(base_ref.into()),
            delta: true,
            recall: true,
            ..at(repo.path(), runs.path(), name)
        })
        .unwrap();
        let state = craft_review::state::load(&dir).unwrap();
        assert_eq!(state.diff.base, c1, "{name}");
        if aligns_chain {
            assert_eq!(state.chain.base, c1, "{name} must align chain.base");
        }
        assert_contains_all(&state.context.spec, &["fix: after merge"]);
        assert!(
            !state.context.spec.contains("chore: unrelated trunk"),
            "{name} leaked trunk commit into spec: {}",
            state.context.spec
        );
        let recall = step_out["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == json!("memory-recall"))
            .expect("memory-recall task");
        let prompt = prompt_of(recall);
        assert_contains_all(&prompt, &["- src/other.rs"]);
        assert!(
            !prompt.contains("src/trunk_only.rs"),
            "{name} leaked trunk file into recall: {prompt}"
        );
    }
}
