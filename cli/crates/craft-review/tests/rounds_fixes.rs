//! Integration tests for round-chaining, rescan scope, carry-check bases, red-gate stale link
//! cleanup, and non-fatal limit-stop round-link failures (realm @nick/craft, node #982).

mod common;

use common::rounds::{at, commit, drive, link_of, repo, report, round_one};
use common::{assert_contains_all, ids, prompt_of, scout, submit};
use craft_review::step::{self, Said, StartOptions};
use serde_json::{Value, json};

/// When `ReScope::Rescan` fires on a `--base <reviewed-commit> --delta` run (e.g. after an
/// incomplete round over the whole branch, or `fullEvery=1`), lenses read the true whole-branch
/// diff against trunk (`origin/main`), NOT only `<reviewed-commit>..HEAD`.
#[test]
fn a_delta_rescan_reads_the_whole_branch_from_trunk_not_the_delta_base() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    // Round 1 stops incomplete over the whole branch (from = "").
    let r1_dir = runs.path().join("r1");
    step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let r1_head = craft_review::git::commit_of(repo.path(), "HEAD").unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r1_dir, &["stopped"], &w);
    // Commit touches only src/other.rs; src/lib.rs was changed in the earlier branch commit.
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 7 }\n");
    let s = step::start(&StartOptions {
        base: Some(r1_head),
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    // Scout prompt must show origin/main (the whole branch), covering BOTH src/lib.rs and src/other.rs.
    let prompt = prompt_of(&s["tasks"][0]);
    assert_contains_all(&prompt, &["git diff --stat 'origin/main'...HEAD"]);
    let state = craft_review::state::load(&runs.path().join("r2")).unwrap();
    assert_eq!(state.diff.base, "origin/main");
    assert_eq!(state.diff.files, ["src/lib.rs", "src/other.rs"]);
    let done = drive(&runs.path().join("r2"), s, &[]);
    assert_eq!(done["reReview"]["scope"], json!("rescan"));
}

/// When `ReScope::Rescan` fires on `--base <commit> --delta` in a repo without an `origin` default
/// branch, the run falls back to `ReScope::Fixes` with a degraded note instead of falsely claiming
/// the whole branch was read.
#[test]
fn a_delta_rescan_without_trunk_falls_back_without_claiming_whole_branch() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1_dir = runs.path().join("r1");
    step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let r1_head = craft_review::git::commit_of(repo.path(), "HEAD").unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r1_dir, &["stopped"], &w);
    // Remove origin/main so trunk cannot be resolved.
    common::git(
        repo.path(),
        &["update-ref", "-d", "refs/remotes/origin/main"],
    );
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 7 }\n");
    let s = step::start(&StartOptions {
        base: Some(r1_head),
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(&runs.path().join("r2"), s, &[]);
    let text = report(&done);
    assert_eq!(done["reReview"]["scope"], json!("fixes"), "{done}");
    assert!(
        !text.contains("its lenses reviewed the whole diff again"),
        "must not falsely claim whole branch was read: {text}"
    );
    assert_contains_all(&text, &["origin has no default branch"]);
}

/// When an incomplete round stops during `ReScope::Rescan` before carry-checks complete, it
/// preserves the prior round's carry-check base so the next round's carry-check does not skip
/// commits made before the incomplete rescan stopped.
#[test]
fn an_incomplete_rescan_preserves_the_prior_carry_check_base() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = round_one(repo.path(), runs.path());
    // Mark round 1's first finding as author-rejected so carry-check runs on later rounds.
    let r1_path = runs.path().join("r1/round.json");
    let mut r1_link: Value =
        serde_json::from_str(&std::fs::read_to_string(&r1_path).unwrap()).unwrap();
    r1_link["ledger"][0]["disposition"] = json!("rejected");
    std::fs::write(&r1_path, r1_link.to_string()).unwrap();
    // Commit C2 changes src/lib.rs, then round 2 starts a ReScope::Rescan (fullEvery=2) and stops.
    let c2 = commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let r2 = runs.path().join("r2");
    step::start(&StartOptions {
        full_every: 2,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r2, &["stopped"], &w);
    let r2_link = link_of(&r2);
    assert_eq!(r2_link["incomplete"], json!(true), "{r2_link}");
    assert_eq!(
        r2_link.get("from"),
        None,
        "rescan incomplete link keeps empty from so next round still rescans: {r2_link}"
    );
    assert_eq!(r2_link["carryFrom"], json!(r1), "{r2_link}");
    // Commit C3 touches only src/other.rs; round 3 starts and must carry-check from r1 (NOT c2!).
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 3 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    let carry = s["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"].as_str().unwrap().starts_with("carry-"))
        .expect("carry-check task");
    let prompt = prompt_of(carry);
    assert_contains_all(&prompt, &[&r1]);
    assert!(
        !prompt.contains(&c2),
        "carry-check must not start at incomplete rescan head {c2}: {prompt}"
    );
}

/// If a stale incomplete `round.json` exists in a run directory when a non-fresh red-gated run
/// finishes, `phases::file_round` removes that stale record rather than leaving it behind.
#[test]
fn a_resumed_red_gated_run_removes_any_stale_incomplete_round_link() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let r2 = runs.path().join("r2");
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    // Simulate a red gate on r2 and a stale incomplete round.json from an earlier crash/version.
    let mut state = craft_review::state::load(&r2).unwrap();
    state.gate.tracks.push(craft_review::gate::Track {
        profile: "rust".into(),
        status: craft_review::gate::Status::Fail,
        failed_checks: vec!["clippy".into()],
        ..craft_review::gate::Track::default()
    });
    state.exit = state.gate.exit();
    // Keep only adjudicators pending (matching a red-gated run with priors).
    state.tasks.retain(|t| t.id.starts_with("adjudicate-"));
    craft_review::state::save(&r2, &state).unwrap();
    let mut prior_link = craft_review::chain::record(
        &state.chain.repo,
        state.chain.branch.as_deref().unwrap(),
        &state.diff.head,
        2,
        Vec::new(),
    );
    prior_link.incomplete = true;
    craft_review::chain::file_record(&r2, &prior_link).unwrap();
    assert!(r2.join("round.json").exists());
    // Answer the adjudicators so the red-gated run finishes cleanly.
    let mut answers = serde_json::Map::new();
    for id in ids(&s) {
        if id.starts_with("adjudicate-") {
            answers.insert(
                id,
                json!({"status": "still-open", "currentLine": 1, "note": "", "invariant": "i", "attack": ""}),
            );
        }
    }
    let done = submit(&r2, Value::Object(answers));
    assert_eq!(done["done"], json!(true), "{done}");
    assert!(
        !r2.join("round.json").exists(),
        "stale incomplete round.json must be removed when a non-fresh red-gated run finishes"
    );
}

/// When a limit stop fails to write `round.json`, `stop::step` does not return `Err(NoReport)`
/// after `state.json` is already committed — it finishes the stop step cleanly with `unlinked`.
#[test]
fn a_limit_stop_whose_round_link_cannot_be_written_still_commits_the_stop() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    submit(&r1, json!({"scout-rust": scout("small", &["errors"])}));
    // Block round.json creation by placing a directory at its path.
    std::fs::create_dir(r1.join("round.json")).unwrap();
    let said = Said {
        limit: Some("You've hit your limit"),
        ..Said::default()
    };
    let s = step::submit_with(&r1, None, &said)
        .expect("limit stop must succeed even when round.json cannot be written");
    assert_eq!(s["done"], json!(true), "{s}");
    assert_eq!(s["stopped"]["cause"], json!("limit"), "{s}");
    assert!(
        s["unlinked"]
            .as_str()
            .is_some_and(|u| u.starts_with(craft_review::rereview::interrupted::NOT_LEFT)),
        "expected unlinked field on stopped step: {s}"
    );
    assert_contains_all(
        &report(&s),
        &[craft_review::rereview::interrupted::NOT_LEFT],
    );
}

/// Commits a change to `file` with message `msg` and returns the new HEAD commit SHA.
#[expect(clippy::unwrap_used, reason = "test helper fails loudly")]
fn commit_msg(repo: &std::path::Path, file: &str, text: &str, msg: &str) -> String {
    std::fs::write(repo.join(file), text).unwrap();
    common::git(repo, &["commit", "-qam", msg]);
    craft_review::git::commit_of(repo, "HEAD").unwrap()
}

/// Drives a run with `memory-recall` answered empty and lenses reporting no findings.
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

/// A `--delta` run upgraded to `ReScope::Rescan` clears `run.delta`, refreshes whole-branch `spec`
/// and `memory-recall` scope, reports `lensScope: "full"`, and approves cleanly at full depth.
#[test]
fn a_delta_rescan_refreshes_spec_recall_and_approves_at_full_depth() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let r1_head = craft_review::git::commit_of(repo.path(), "HEAD").unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r1, &["stopped"], &w);

    commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 7 }\n",
        "fix: add g implementation",
    );
    let r2 = runs.path().join("r2");
    let s = step::start(&StartOptions {
        base: Some(r1_head),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();

    let state = craft_review::state::load(&r2).unwrap();
    assert!(
        !state.delta,
        "ReScope::Rescan must clear run.delta so the round is not treated as delta"
    );
    assert_eq!(s["lensScope"], json!("full"), "{s}");
    assert_contains_all(
        &state.context.spec,
        &[
            "feat: add f, which never fails",
            "fix: add g implementation",
        ],
    );
    let recall = s["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert_contains_all(&prompt_of(recall), &["- src/lib.rs", "- src/other.rs"]);
    assert_eq!(state.diff.base, "origin/main");

    let done = drive_clean_with_recall(&r2, s);
    assert_eq!(done["reReview"]["scope"], json!("rescan"), "{done}");
    assert_eq!(done["lensScope"], json!("full"), "{done}");
    assert_eq!(
        done["verdict"],
        json!("Approve"),
        "full-depth rescan must approve cleanly, not be capped at Warning: {done}"
    );
}

/// On `ReScope::Fixes` when `prior.read_from()` precedes `--base` (including `--base == HEAD`),
/// `resolve_scope` refreshes `spec` and `memory-recall` from the wider `prior.read_from()..HEAD`
/// diff instead of leaving them narrowed to `--base..HEAD`.
#[test]
fn resolve_scope_refreshes_spec_and_memory_recall_when_fixes_prior_precedes_delta_base() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    // Round 1 finishes cleanly at C1.
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let d1 = drive(&r1, s1, &[]);
    let c1 = d1["head"].as_str().unwrap().to_owned();

    // Commit C2 changes src/other.rs; round 2 starts delta from C1 and stops incomplete at C2.
    let c2 = commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "feat: change other in c2",
    );
    let r2 = runs.path().join("r2");
    step::start(&StartOptions {
        base: Some(c1.clone()),
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r2, &["stopped"], &w);

    // Case 1: --base C2 --delta at HEAD == C2 (branch_diff is empty, prior.read_from() == C1).
    let r3 = runs.path().join("r3");
    let s3 = step::start(&StartOptions {
        base: Some(c2.clone()),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    let state3 = craft_review::state::load(&r3).unwrap();
    assert_eq!(
        state3.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(state3.diff.files, ["src/other.rs"]);
    assert_contains_all(&state3.context.spec, &["feat: change other in c2"]);
    let recall3 = s3["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task must run for C1..C2 even when --base == HEAD");
    assert_contains_all(&prompt_of(recall3), &["- src/other.rs"]);
    assert_eq!(state3.diff.base, c1);
    assert_eq!(
        state3.chain.base, c1,
        "widened delta must update chain.base to match diff.base"
    );

    // Case 2: commit C3 on src/lib.rs, then --base C2 --delta at HEAD == C3.
    commit_msg(
        repo.path(),
        "src/lib.rs",
        "pub fn f() -> u8 { 3 }\n",
        "feat: change lib in c3",
    );
    let r4 = runs.path().join("r4");
    let s4 = step::start(&StartOptions {
        base: Some(c2),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r4")
    })
    .unwrap();
    let state4 = craft_review::state::load(&r4).unwrap();
    assert_eq!(
        state4.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(state4.diff.files, ["src/lib.rs", "src/other.rs"]);
    assert_contains_all(
        &state4.context.spec,
        &["feat: change other in c2", "feat: change lib in c3"],
    );
    let recall4 = s4["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert_contains_all(&prompt_of(recall4), &["- src/lib.rs", "- src/other.rs"]);
    assert_eq!(state4.diff.base, c1);
    assert_eq!(
        state4.chain.base, c1,
        "widened delta must update chain.base to match diff.base"
    );
    let done4 = drive_clean_with_recall(&r4, s4);
    assert_eq!(done4["base"], json!(c1), "{done4}");
}

/// When `rescan_diff` cannot resolve `origin` default branch on `--base H2 --delta`, it folds
/// earlier `prior.since` so unfinished commits `H1..H3` are re-read and the fallback stays capped.
#[test]
fn rescan_without_trunk_preserves_prior_since_over_unfinished_commits() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let h1 = drive(&r1, s1, &[])["head"].as_str().unwrap().to_owned();

    let h2 = commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "h2 change",
    );
    let r2 = runs.path().join("r2");
    step::start(&StartOptions {
        base: Some(h1.clone()),
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r2, &["stopped"], &w);

    common::git(
        repo.path(),
        &["update-ref", "-d", "refs/remotes/origin/main"],
    );
    commit_msg(
        repo.path(),
        "src/lib.rs",
        "pub fn f() -> u8 { 3 }\n",
        "h3 change",
    );
    let r3 = runs.path().join("r3");
    let step3 = step::start(&StartOptions {
        base: Some(h2),
        delta: true,
        full_every: 3,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    let state3 = craft_review::state::load(&r3).unwrap();
    assert_eq!(
        state3.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert!(state3.delta, "no-trunk fallback must remain a delta run");
    // Round 3 falls on the period, but reads the fix commits after an unfinished round: it keeps
    // the full depth asked (realm @nick/craft, node #1057).
    assert!(!state3.light, "the depth asked stands");
    assert!(!state3.chain.lightened);
    assert_eq!(state3.diff.merge_base, h1);
    assert_eq!(state3.chain.base, h1);
    assert_eq!(state3.diff.files, ["src/lib.rs", "src/other.rs"]);
    assert_eq!(state3.chain.prior.as_ref().unwrap().read_from(), h1);
    let degraded = state3.degraded.join("\n");
    assert_contains_all(&degraded, &["origin has no default branch", &h1]);
    let done3 = drive(&r3, step3, &[]);
    assert_eq!(done3["base"], json!(h1), "{done3}");
    assert_eq!(done3["lensScope"], json!("delta"), "{done3}");
    assert_eq!(done3["verdict"], json!("Warning"), "{done3}");
}

/// When `rescan_diff` cannot resolve `origin` default branch after an incomplete rescan that
/// preserved `carry_from`, it folds `carry_from` so unfinished commits `H1..H3` and carry-checks
/// start at `H1` rather than advancing to `H2`.
#[test]
fn rescan_without_trunk_preserves_prior_carry_from_over_unfinished_commits() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let c1 = round_one(repo.path(), runs.path());
    let r1_link_path = runs.path().join("r1/round.json");
    let mut r1_link: Value =
        serde_json::from_str(&std::fs::read_to_string(&r1_link_path).unwrap()).unwrap();
    r1_link["ledger"][0]["disposition"] = json!("rejected");
    std::fs::write(&r1_link_path, r1_link.to_string()).unwrap();

    let c2 = commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "c2 change",
    );
    let r2 = runs.path().join("r2");
    step::start(&StartOptions {
        full_every: 2,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r2, &["stopped"], &w);

    common::git(
        repo.path(),
        &["update-ref", "-d", "refs/remotes/origin/main"],
    );
    commit_msg(
        repo.path(),
        "src/lib.rs",
        "pub fn f() -> u8 { 3 }\n",
        "c3 change",
    );
    let r3 = runs.path().join("r3");
    let step3 = step::start(&StartOptions {
        base: Some(c2.clone()),
        delta: true,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    let state3 = craft_review::state::load(&r3).unwrap();
    assert_eq!(
        state3.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(state3.diff.merge_base, c1);
    assert_eq!(state3.chain.base, c1);
    assert_eq!(state3.diff.files, ["src/lib.rs", "src/other.rs"]);
    assert_eq!(
        state3.chain.prior.as_ref().unwrap().carry_from(),
        Some(c1.as_str())
    );
    let carry = step3["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"].as_str().unwrap().starts_with("carry-"))
        .expect("carry-check task");
    let carry_prompt = prompt_of(carry);
    assert_contains_all(&carry_prompt, &[&c1]);
    assert!(!carry_prompt.contains(&c2), "{carry_prompt}");
}

/// Advances `origin/main` with a new commit touching `file` and merges it into the current branch.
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

/// Normal linear `ReScope::Fixes` (where `diff.merge_base` is newer than `branch_base`) and
/// post-`origin/main`-merge `ReScope::Fixes` (where `diff.merge_base` and `branch_base` are
/// incomparable) must NOT widen — both preserve whole-branch `spec`, `recall_paths`, `recall_base`,
/// and `chain.base` (`origin/main`).
#[test]
fn resolve_scope_does_not_widen_on_linear_or_post_trunk_merge_fixes() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    // Round 1 finishes at c1 (touches src/lib.rs with msg "feat: add f, which never fails").
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    drive(&r1, s1, &[]);

    // Case 1: linear ReScope::Fixes — c2 touches only src/other.rs.
    commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "fix: add g in c2",
    );
    let r2 = runs.path().join("r2");
    let s2 = step::start(&StartOptions {
        recall: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let state2 = craft_review::state::load(&r2).unwrap();
    assert_eq!(
        state2.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(state2.diff.files, ["src/other.rs"]);
    assert_eq!(state2.chain.base, "origin/main");
    assert_contains_all(
        &state2.context.spec,
        &["feat: add f, which never fails", "fix: add g in c2"],
    );
    let recall2 = s2["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert_contains_all(&prompt_of(recall2), &["- src/lib.rs", "- src/other.rs"]);
    let done2 = drive_clean_with_recall(&r2, s2);
    assert_eq!(done2["base"], json!("origin/main"), "{done2}");

    // Case 2: merge a newer origin/main into the branch, then commit c3 on src/other.rs.
    // Now diff.merge_base (c2) and branch_base (new origin/main) are incomparable.
    merge_trunk_commit(
        repo.path(),
        "src/trunk_only.rs",
        "pub fn t() {}\n",
        "chore: trunk advance",
    );
    commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 3 }\n",
        "fix: update g in c3",
    );
    let r3 = runs.path().join("r3");
    let s3 = step::start(&StartOptions {
        recall: true,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    let state3 = craft_review::state::load(&r3).unwrap();
    assert_eq!(
        state3.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(state3.diff.files, ["src/other.rs"]);
    assert_eq!(
        state3.chain.base, "origin/main",
        "incomparable post-trunk-merge Fixes must keep chain.base == origin/main"
    );
    assert_contains_all(
        &state3.context.spec,
        &["feat: add f, which never fails", "fix: update g in c3"],
    );
    let recall3 = s3["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert_contains_all(&prompt_of(recall3), &["- src/lib.rs", "- src/other.rs"]);
    assert!(
        !prompt_of(recall3).contains("src/trunk_only.rs"),
        "post-trunk-merge recall must not include trunk-only files: {}",
        prompt_of(recall3)
    );
    let done3 = drive_clean_with_recall(&r3, s3);
    assert_eq!(done3["base"], json!("origin/main"), "{done3}");
}

/// When a widened `--delta` crosses a trunk merge, `open::across` strips unrelated trunk commits
/// and files before `spec` and `memory-recall` are snapshotted, and `chain.base` tracks the
/// widened diff base.
#[test]
fn widened_delta_across_trunk_merge_excludes_trunk_files_and_updates_chain_base() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    // Round 1 finishes at c1.
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let c1 = drive(&r1, s1, &[])["head"].as_str().unwrap().to_owned();

    // Commit c2 changes src/other.rs; round 2 starts delta from c1 and stops incomplete at c2.
    let c2 = commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 2 }\n",
        "feat: branch work in c2",
    );
    let r2 = runs.path().join("r2");
    step::start(&StartOptions {
        base: Some(c1.clone()),
        delta: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let w = craft_review::filing::StoreWriter::default();
    craft_review::filing::unfinished(&r2, &["stopped"], &w);

    // Merge an unrelated trunk commit, then add c3 on src/lib.rs.
    merge_trunk_commit(
        repo.path(),
        "src/trunk_only.rs",
        "pub fn t() {}\n",
        "chore: unrelated trunk commit",
    );
    commit_msg(
        repo.path(),
        "src/lib.rs",
        "pub fn f() -> u8 { 3 }\n",
        "feat: branch work in c3",
    );

    // Round 3 asks for --base c2 --delta --recall, which widens back to c1 across the trunk merge.
    let r3 = runs.path().join("r3");
    let s3 = step::start(&StartOptions {
        base: Some(c2),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    let state3 = craft_review::state::load(&r3).unwrap();
    assert_eq!(
        state3.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert!(
        state3
            .diff
            .across
            .as_ref()
            .is_some_and(|a| !a.synthetic.is_empty()),
        "expected synthetic base across trunk merge: {:?}",
        state3.diff.across
    );
    assert_eq!(state3.diff.base, c1);
    assert_eq!(state3.chain.base, c1);
    assert_eq!(state3.diff.files, ["src/lib.rs", "src/other.rs"]);
    assert_contains_all(
        &state3.context.spec,
        &["feat: branch work in c2", "feat: branch work in c3"],
    );
    assert!(
        !state3
            .context
            .spec
            .contains("chore: unrelated trunk commit"),
        "widened spec must not leak merged trunk commit: {}",
        state3.context.spec
    );
    let recall3 = s3["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    let recall_prompt = prompt_of(recall3);
    assert_contains_all(&recall_prompt, &["- src/lib.rs", "- src/other.rs"]);
    assert!(
        !recall_prompt.contains("src/trunk_only.rs"),
        "widened recall must not leak merged trunk files: {recall_prompt}"
    );
    let done3 = drive_clean_with_recall(&r3, s3);
    assert_eq!(done3["base"], json!(c1), "{done3}");
}

/// When a prior round's head `C1` was merged into `origin/main` as `M1 = merge(T1, C1)` and the
/// branch fast-forwarded to `M1` before adding `C2`, a whole-branch re-review (no `--delta --base`)
/// must NOT widen: it preserves `chain.base == "origin/main"` and clean whole-branch `spec` /
/// `memory-recall` without leaking `T1`.
#[test]
fn whole_branch_fixes_after_prior_head_merged_into_trunk_does_not_leak_trunk() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let c1 = drive(&r1, s1, &[])["head"].as_str().unwrap().to_owned();

    // Advance origin/main with unrelated T1, merge C1 into origin/main (T1 first parent, C1 second),
    // then fast-forward our branch to origin/main and add C2.
    let branch = craft_review::git::branch(repo.path()).unwrap();
    common::git(repo.path(), &["checkout", "-q", "--detach", "origin/main"]);
    std::fs::write(repo.path().join("src/trunk_only.rs"), "pub fn t() {}\n").unwrap();
    common::git(repo.path(), &["add", "."]);
    common::git(repo.path(), &["commit", "-qm", "chore: unrelated trunk T1"]);
    common::git(
        repo.path(),
        &["merge", "-q", "--no-ff", "-m", "merge c1 into main", &c1],
    );
    common::git(
        repo.path(),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    common::git(repo.path(), &["checkout", "-q", &branch]);
    common::git(repo.path(), &["merge", "-q", "--ff-only", "origin/main"]);
    commit_msg(
        repo.path(),
        "src/other.rs",
        "pub fn g() -> u8 { 9 }\n",
        "feat: part 2 after merge",
    );

    let r2 = runs.path().join("r2");
    let s2 = step::start(&StartOptions {
        recall: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let state2 = craft_review::state::load(&r2).unwrap();
    assert_eq!(
        state2.context.re_review,
        craft_review::prompts::ReScope::Fixes
    );
    assert_eq!(
        state2.chain.base, "origin/main",
        "whole-branch re-review must keep chain.base == origin/main"
    );
    assert!(
        !state2.context.spec.contains("chore: unrelated trunk T1"),
        "whole-branch spec must not leak trunk T1: {}",
        state2.context.spec
    );
    let recall2 = s2["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert!(
        !prompt_of(recall2).contains("src/trunk_only.rs"),
        "whole-branch recall must not leak trunk-only file: {}",
        prompt_of(recall2)
    );
    let done2 = drive_clean_with_recall(&r2, s2);
    assert_eq!(done2["base"], json!("origin/main"), "{done2}");
}

/// On `--delta --base <rev>` when `<rev>` is a short SHA matching `prior.read_from()` across a
/// trunk merge, or an incomparable sibling commit merged into the branch, `chain.base` tracks
/// `diff.base` (the canonical reviewed commit) and `spec` / `memory-recall` match the reviewed
/// post-`open::across` diff.
#[test]
fn delta_base_fixes_aligns_chain_base_for_short_sha_and_incomparable_sibling() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    // Base commit A on branch (initial branch commit from repo()).
    let a = craft_review::git::commit_of(repo.path(), "HEAD").unwrap();
    // Commit B on branch; Round 1 finishes at B.
    let b = commit_msg(
        repo.path(),
        "src/lib.rs",
        "pub fn f() -> u8 { 2 }\n",
        "feat: commit B",
    );
    let r1 = runs.path().join("r1");
    let s1 = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    drive(&r1, s1, &[]);

    // Sibling branch off A adds C touching src/other.rs; merge C into main branch.
    let branch = craft_review::git::branch(repo.path()).unwrap();
    common::git(repo.path(), &["checkout", "-qb", "sibling", &a]);
    std::fs::write(repo.path().join("src/other.rs"), "pub fn g() -> u8 { 5 }\n").unwrap();
    common::git(repo.path(), &["commit", "-qam", "feat: sibling commit C"]);
    let c = craft_review::git::commit_of(repo.path(), "HEAD").unwrap();
    common::git(repo.path(), &["checkout", "-q", &branch]);
    common::git(
        repo.path(),
        &["merge", "-q", "--no-ff", "-m", "merge sibling", "sibling"],
    );

    // Case 1: --delta --base <C> where C and prior.read_from() (B) are incomparable siblings.
    let r2 = runs.path().join("r2");
    let s2 = step::start(&StartOptions {
        base: Some(c),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let state2 = craft_review::state::load(&r2).unwrap();
    assert_eq!(state2.diff.base, b);
    assert_eq!(
        state2.chain.base, b,
        "incomparable --delta --base must align chain.base with diff.base"
    );
    assert_eq!(state2.diff.files, ["src/other.rs"]);
    assert_contains_all(&state2.context.spec, &["feat: sibling commit C"]);
    let recall2 = s2["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert_contains_all(&prompt_of(recall2), &["- src/other.rs"]);
    let done2 = drive_clean_with_recall(&r2, s2);
    assert_eq!(done2["base"], json!(b), "{done2}");
    let h2 = done2["head"].as_str().unwrap().to_owned();

    // Case 2: merge trunk, add fix commit, and pass short SHA of h2 to --delta --base.
    merge_trunk_commit(
        repo.path(),
        "src/trunk_only.rs",
        "pub fn t() {}\n",
        "chore: trunk commit",
    );
    commit_msg(
        repo.path(),
        "src/lib.rs",
        "pub fn f() -> u8 { 4 }\n",
        "fix: after trunk merge",
    );
    let short_h2: String = h2.chars().take(8).collect();
    let r3 = runs.path().join("r3");
    let s3 = step::start(&StartOptions {
        base: Some(short_h2),
        delta: true,
        recall: true,
        ..at(repo.path(), runs.path(), "r3")
    })
    .unwrap();
    let state3 = craft_review::state::load(&r3).unwrap();
    assert_eq!(state3.diff.base, h2);
    assert_eq!(
        state3.chain.base, h2,
        "short-SHA --delta --base must normalize chain.base to match diff.base so synthetic across-merge base is kept"
    );
    assert!(
        state3
            .diff
            .across
            .as_ref()
            .is_some_and(|a| !a.synthetic.is_empty()),
        "expected synthetic base across trunk merge"
    );
    assert!(!state3.context.spec.contains("chore: trunk commit"));
    let recall3 = s3["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == json!("memory-recall"))
        .expect("memory-recall task");
    assert!(!prompt_of(recall3).contains("src/trunk_only.rs"));
    let done3 = drive_clean_with_recall(&r3, s3);
    assert_eq!(done3["base"], json!(h2), "{done3}");
}
