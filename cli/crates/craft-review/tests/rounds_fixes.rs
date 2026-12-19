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
