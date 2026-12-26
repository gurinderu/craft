//! Stale `Fate::Unverified` Low/Info priors are cleared once their originating lens(es) re-read
//! the file cleanly without re-reporting them, and stay carried whenever the file was not re-read
//! cleanly or the finding was re-reported.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::rounds::{at, commit, report};
use common::{git, ids, lens, scout, submit, verdict};
use craft_review::step::{self, StartOptions};
use serde_json::{Map, Value, json};

const AGENTS_MD: &str = "crates/k8s-contracts/AGENTS.md";

/// A repository with `src/lib.rs` (Rust) and `crates/k8s-contracts/AGENTS.md` (general prose),
/// both modified after `origin/main`.
fn repo_with_agents_md() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::create_dir_all(d.join("crates/k8s-contracts")).unwrap();
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    std::fs::write(
        d.join(AGENTS_MD),
        "# Contracts\n\nline 3\nline 4\nline 5\nold claim\n",
    )
    .unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    std::fs::write(
        d.join(AGENTS_MD),
        "# Contracts\n\nline 3\nline 4\nline 5\nstale claim\n",
    )
    .unwrap();
    git(
        d,
        &["commit", "-qam", "feat: update lib and contracts docs"],
    );
    dir
}

/// Low single-lens finding on `crates/k8s-contracts/AGENTS.md:6` from `general:intent`.
fn low_agents_finding() -> Value {
    json!({
        "severity": "Low",
        "title": "stale claim in AGENTS.md",
        "file": AGENTS_MD,
        "line": 6,
        "why": "line 6 contradicts code",
        "fix": "update line 6",
        "blastRadius": "",
        "source": "intent",
        "ruleId": "INT-001",
        "whereChecked": "",
        "harmLevel": "self-healing",
        "harm": "minor doc drift"
    })
}

/// Builds the lens answer for a `lens-<profile>-<lens>-r<n>` task id from `by_lens` (r1 only).
fn lens_answer(id: &str, by_lens: &[(&str, &[Value])]) -> Value {
    let parts: Vec<&str> = id.split('-').collect();
    let lens_name = parts[2..parts.len() - 1].join("-");
    let found = if id.ends_with("-r1") {
        by_lens
            .iter()
            .find(|(k, _)| *k == lens_name)
            .map_or(&[][..], |(_, v)| *v)
    } else {
        &[][..]
    };
    lens(&lens_name, found)
}

/// Drives a run with per-lens findings (`lens_id` -> findings in r1), optional dropped task ids,
/// and adjudicator status.
fn drive(
    run: &Path,
    mut s: Value,
    scout_lenses: &[&str],
    by_lens: &[(&str, &[Value])],
    lost: &[&str],
    adjudicate: &str,
) -> Value {
    while s["done"] == json!(false) {
        let mut answers = Map::new();
        for id in ids(&s) {
            if lost.iter().any(|l| id.starts_with(l)) {
                continue;
            }
            let a = if id.starts_with("scout-") {
                scout("small", scout_lenses)
            } else if id.starts_with("lens-") {
                lens_answer(&id, by_lens)
            } else if id.starts_with("dedup-") {
                json!({"groups": []})
            } else if id.starts_with("adjudicate-") {
                json!({"status": adjudicate, "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
            } else if id.starts_with("red-team-") {
                json!({"defeated": false, "attack": ""})
            } else if id.starts_with("verify-batch-") {
                let mut one = verdict(false);
                one["index"] = json!(0);
                json!({"verdicts": [one]})
            } else {
                assert!(id.starts_with("verify-"), "unexpected task id {id}");
                verdict(false)
            };
            answers.insert(id, a);
        }
        s = submit(run, Value::Object(answers));
    }
    s
}

/// Round 1 producing the unverified Low `general:intent` finding at `AGENTS.md:6`.
fn round_one_unverified_low(repo: &Path, runs: &Path) -> Value {
    let finding = [low_agents_finding()];
    let s = step::start(&at(repo, runs, "r1")).unwrap();
    let done = drive(
        &runs.join("r1"),
        s,
        &["errors"],
        &[("intent", &finding)],
        &[],
        "still-open",
    );
    assert_eq!(done["verdict"], json!("Approve"), "{done}");
    assert_eq!(done["ledger"].as_array().unwrap().len(), 1, "{done}");
    assert_eq!(done["ledger"][0]["tier"], json!("unverified"));
    assert_eq!(done["ledger"][0]["disposition"], json!("open"));
    done
}

#[test]
fn unverified_low_prior_is_cleared_on_whole_range_rescan_when_originating_lens_re_reads_cleanly() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();
    round_one_unverified_low(repo.path(), runs.path());

    // Author fixes crates/k8s-contracts/AGENTS.md:6.
    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\n\nline 3\nline 4\nline 5\naccurate claim\n",
    );

    // Round 2: whole-range rescan; general:intent runs cleanly and does NOT re-report it.
    let s = step::start(&StartOptions {
        full_every: 1,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(done["reReview"]["scope"], json!("rescan"), "{done}");
    assert_eq!(done["reReview"]["unverified"], json!(0), "{done}");
    assert_eq!(done["reReview"]["cleared"], json!(1), "{done}");
    assert_eq!(done["reReview"]["resolved"], json!(0), "{done}");
    assert_eq!(done["reReview"]["retired"], json!(0), "{done}");
    assert!(
        done["ledger"].as_array().unwrap().is_empty(),
        "stale unverified Low must not be written as open or fake tombstone: {}",
        done["ledger"]
    );
    let text = report(&done);
    assert!(
        !text.contains("Carried unverified"),
        "report must not print Carried unverified for cleared prior:\n{text}"
    );
}

#[test]
fn unverified_low_prior_stays_carried_on_fixes_delta_even_when_file_edited() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();
    round_one_unverified_low(repo.path(), runs.path());

    // Author fixes crates/k8s-contracts/AGENTS.md:6; Round 2 is a ReScope::Fixes delta round.
    // Fixes-delta prompts instruct lenses not to re-report prior findings, so unverified priors
    // must NOT be retired on ReScope::Fixes.
    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\n\nline 3\nline 4\nline 5\naccurate claim\n",
    );
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(done["reReview"]["scope"], json!("fixes"), "{done}");
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    assert!(
        done["reReview"].get("cleared").is_none(),
        "cleared must be omitted when 0: {}",
        done["reReview"]
    );
    let rows = done["ledger"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        1,
        "unverified Low must stay carried on Fixes delta: {rows:?}"
    );
    assert_eq!(rows[0]["disposition"], json!("open"));
    assert_eq!(rows[0]["tier"], json!("unverified"));
    assert!(report(&done).contains("Carried unverified"));
}

#[test]
fn unverified_low_prior_stays_carried_on_delta_when_file_is_untouched() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();
    round_one_unverified_low(repo.path(), runs.path());

    // Author edits ONLY src/lib.rs; crates/k8s-contracts/AGENTS.md is untouched in this delta.
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(done["reReview"]["scope"], json!("fixes"), "{done}");
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    let rows = done["ledger"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["disposition"], json!("open"));
    assert_eq!(rows[0]["tier"], json!("unverified"));
    assert!(report(&done).contains("Carried unverified"));
}

#[test]
fn unverified_low_prior_stays_carried_when_originating_lens_fails() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();
    round_one_unverified_low(repo.path(), runs.path());

    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\n\nline 3\nline 4\nline 5\naccurate claim\n",
    );
    // Originating lens (`intent`, merged into `lens-rust-intent-r1`) fails -> INCOMPLETE.
    let s = step::start(&StartOptions {
        full_every: 1,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[],
        &["lens-rust-intent"],
        "still-open",
    );
    assert!(
        done["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{done}"
    );
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    assert_eq!(done["ledger"].as_array().unwrap().len(), 1, "{done}");
    assert!(report(&done).contains("Carried unverified"));
}

#[test]
fn unverified_low_prior_stays_carried_when_unrelated_lens_makes_round_incomplete() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();
    round_one_unverified_low(repo.path(), runs.path());

    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\n\nline 3\nline 4\nline 5\naccurate claim\n",
    );
    // `intent` runs cleanly, but `errors` fails -> whole round is INCOMPLETE, so no prior is cleared.
    let s = step::start(&StartOptions {
        full_every: 1,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[],
        &["lens-rust-errors"],
        "still-open",
    );
    assert!(
        done["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{done}"
    );
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    assert_eq!(done["ledger"].as_array().unwrap().len(), 1, "{done}");
    assert!(report(&done).contains("Carried unverified"));
}

#[test]
fn unverified_low_prior_stays_carried_when_originating_lens_is_skipped_in_light_depth() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();

    // Round 1 (full): whole-diff `compat` lens emits a Low unverified finding on src/lib.rs.
    let mut compat_low = low_agents_finding();
    compat_low["file"] = json!("src/lib.rs");
    compat_low["line"] = json!(1);
    compat_low["source"] = json!("compat");
    compat_low["ruleId"] = json!("CMP-001");
    let s = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let r1 = drive(
        &runs.path().join("r1"),
        s,
        &["errors", "compat"],
        &[("compat", &[compat_low])],
        &[],
        "still-open",
    );
    assert_eq!(r1["ledger"].as_array().unwrap().len(), 1, "{r1}");
    assert_eq!(r1["ledger"][0]["source"], json!("compat"));
    assert_eq!(r1["ledger"][0]["tier"], json!("unverified"));

    // Round 2 (`light: true`): `compat` is skipped by light depth, even though src/lib.rs changed.
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = step::start(&StartOptions {
        light: true,
        full_every: 1,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors", "compat"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    assert_eq!(done["ledger"].as_array().unwrap().len(), 1, "{done}");
    assert!(report(&done).contains("Carried unverified"));
}

#[test]
fn unverified_low_prior_stays_carried_on_unchanged_tree_round() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();
    round_one_unverified_low(repo.path(), runs.path());

    // Round 2 with no changes -> unchanged-tree exit, no lenses ran.
    let done = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    assert_eq!(done["done"], json!(true), "{done}");
    assert!(done["reReview"]["unchanged"].is_object(), "{done}");
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    assert_eq!(done["ledger"].as_array().unwrap().len(), 1, "{done}");
}

#[test]
fn unverified_low_prior_re_reported_by_lens_is_kept_once_not_duplicated() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();
    round_one_unverified_low(repo.path(), runs.path());

    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\n\nline 3\nline 4\nline 5\nstill stale claim\n",
    );
    let finding = [low_agents_finding()];
    let s = step::start(&StartOptions {
        full_every: 1,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[("intent", &finding)],
        &[],
        "still-open",
    );
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    let rows = done["ledger"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "must keep exactly one ledger row: {rows:?}");
    assert_eq!(rows[0]["tier"], json!("unverified"));
    assert_eq!(done["unverifiedLow"]["count"], json!(1), "{done}");
}

#[test]
fn confirmed_priors_remain_unaffected_and_judged_normally() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();

    // Round 1: confirmed High + confirmed Medium on src/lib.rs, plus unverified Low on AGENTS.md.
    let high = json!({
        "severity": "High", "title": "f returns 1", "file": "src/lib.rs", "line": 1,
        "why": "wrong", "fix": "fix", "blastRadius": "", "source": "errors", "ruleId": "RS-X",
        "whereChecked": "", "harmLevel": "intent-unmet", "harm": "wrong result"
    });
    let medium = json!({
        "severity": "Medium", "title": "missing guard", "file": "src/lib.rs", "line": 1,
        "why": "wrong", "fix": "fix", "blastRadius": "", "source": "errors", "ruleId": "RS-M",
        "whereChecked": "", "harmLevel": "intent-unmet", "harm": "missing guard"
    });
    let low_agents = low_agents_finding();
    let s = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let r1 = drive(
        &runs.path().join("r1"),
        s,
        &["errors"],
        &[("errors", &[high, medium]), ("intent", &[low_agents])],
        &[],
        "still-open",
    );
    assert_eq!(r1["ledger"].as_array().unwrap().len(), 3, "{r1}");

    // Round 2: edit both files; adjudicators say still-open; lenses report nothing.
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\n\nline 3\nline 4\nline 5\naccurate claim\n",
    );
    let s = step::start(&StartOptions {
        full_every: 1,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(done["reReview"]["stillOpen"], json!(2), "{done}");
    assert_eq!(done["reReview"]["unverified"], json!(0), "{done}");
    let rows = done["ledger"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        2,
        "only the 2 confirmed priors remain: {rows:?}"
    );
    assert!(rows.iter().all(|r| r["tier"] == json!("confirmed")));
}

#[test]
fn unverified_low_prior_stays_carried_on_narrowed_post_incomplete_rescan() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();

    // Round 1: `intent` finishes cleanly and emits an unverified Low on AGENTS.md, while `errors`
    // fails -> INCOMPLETE round whose link records `intent` as already read through R1's head.
    let finding = [low_agents_finding()];
    let s = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let r1 = drive(
        &runs.path().join("r1"),
        s,
        &["errors"],
        &[("intent", &finding)],
        &["lens-rust-errors"],
        "still-open",
    );
    assert_eq!(r1["verdict"], json!("INCOMPLETE"), "{r1}");
    assert_eq!(r1["ledger"].as_array().unwrap().len(), 1, "{r1}");

    // Author edits AGENTS.md; Round 2 follows up the INCOMPLETE round (`ReScope::Rescan`), so
    // `intent` is narrowed (`!e.since.is_empty()`) to only what changed since R1.
    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\n\nline 3\nline 4\nline 5\naccurate claim\n",
    );
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(done["reReview"]["scope"], json!("rescan"), "{done}");
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    assert!(done["reReview"].get("cleared").is_none(), "{done}");
    assert_eq!(done["ledger"].as_array().unwrap().len(), 1, "{done}");
    assert!(report(&done).contains("Carried unverified"));
}

#[test]
fn unmarked_full_depth_verifiable_prior_survives_light_rescans_and_retires_on_full_rescan() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();

    // Case A: Round 1 is an INCOMPLETE full round leaving a full-depth verifiable Low (SAF-001)
    // unverified because its verifier failed.
    let mut saf_low = low_agents_finding();
    saf_low["file"] = json!("src/lib.rs");
    saf_low["line"] = json!(1);
    saf_low["source"] = json!("errors");
    saf_low["ruleId"] = json!("SAF-001");
    saf_low["title"] = json!("unsafe invariant unchecked");
    let s = step::start(&at(repo.path(), runs.path(), "a1")).unwrap();
    let a1 = drive(
        &runs.path().join("a1"),
        s,
        &["errors"],
        &[("errors", &[saf_low.clone()])],
        &["verify-"],
        "still-open",
    );
    assert!(
        a1["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{a1}"
    );
    let a1_link: Value =
        serde_json::from_str(&std::fs::read_to_string(runs.path().join("a1/round.json")).unwrap())
            .unwrap();
    assert_eq!(a1_link["ledger"].as_array().unwrap().len(), 1, "{a1_link}");
    assert_eq!(a1_link["ledger"][0]["tier"], json!("unverified"));

    // Round 2 at light depth (whole-branch Rescan): `errors` runs cleanly and does NOT re-report
    // SAF-001, yet light depth must NEVER drop a full-depth verifiable finding!
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = step::start(&StartOptions {
        light: true,
        full_every: 1,
        ..at(repo.path(), runs.path(), "a2")
    })
    .unwrap();
    let a2 = drive(
        &runs.path().join("a2"),
        s,
        &["errors"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(a2["reReview"]["unverified"], json!(1), "{a2}");
    assert!(a2["reReview"].get("cleared").is_none(), "{a2}");
    assert_eq!(a2["ledger"].as_array().unwrap().len(), 1, "{a2}");

    // Case A2: A second light Rescan (Round 3 after finished light Round 2) STILL does NOT drop
    // the SAF-001 Low carried from incomplete full Round 1 (no `routedSkip` stamp!).
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 3 }\n");
    let s = step::start(&StartOptions {
        light: true,
        full_every: 1,
        ..at(repo.path(), runs.path(), "a3")
    })
    .unwrap();
    let a3 = drive(
        &runs.path().join("a3"),
        s,
        &["errors"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(a3["reReview"]["unverified"], json!(1), "{a3}");
    assert!(a3["reReview"].get("cleared").is_none(), "{a3}");
    assert_eq!(a3["ledger"].as_array().unwrap().len(), 1, "{a3}");

    // Case B: Full rescan (`!light`) after finished light Round 3 retires the unjudged SAF-001 Low
    // once `errors` re-reads `src/lib.rs` cleanly at full depth without reporting it (never
    // permanently wedged).
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 4 }\n");
    let s = step::start(&StartOptions {
        light: false,
        full_every: 1,
        ..at(repo.path(), runs.path(), "a4")
    })
    .unwrap();
    let a4 = drive(
        &runs.path().join("a4"),
        s,
        &["errors"],
        &[],
        &[],
        "still-open",
    );
    assert_eq!(a4["reReview"]["unverified"], json!(0), "{a4}");
    assert_eq!(a4["reReview"]["cleared"], json!(1), "{a4}");
    assert!(a4["ledger"].as_array().unwrap().is_empty(), "{a4}");
}

#[test]
fn finished_light_round_routed_skip_low_retires_on_light_and_full_rescan_unless_verifier_fails() {
    let repo = repo_with_agents_md();
    let mut saf_low = low_agents_finding();
    saf_low["file"] = json!("src/lib.rs");
    saf_low["line"] = json!(1);
    saf_low["source"] = json!("errors");
    saf_low["ruleId"] = json!("SAF-001");
    saf_low["title"] = json!("unsafe invariant unchecked");

    // 1. Finished light round stamps `routedSkip: true`; subsequent light OR full Rescan clears it.
    for next_light in [true, false] {
        let runs = tempfile::tempdir().unwrap();
        let s = step::start(&StartOptions {
            light: true,
            ..at(repo.path(), runs.path(), "b1")
        })
        .unwrap();
        let b1 = drive(
            &runs.path().join("b1"),
            s,
            &["errors"],
            &[("errors", std::slice::from_ref(&saf_low))],
            &[],
            "still-open",
        );
        assert_eq!(b1["ledger"][0]["routedSkip"], json!(true), "{b1}");
        commit(
            repo.path(),
            "src/lib.rs",
            &format!("pub fn f() -> u8 {{ {} }}\n", u8::from(next_light) + 2),
        );
        let s = step::start(&StartOptions {
            light: next_light,
            full_every: 1,
            ..at(repo.path(), runs.path(), "b2")
        })
        .unwrap();
        let b2 = drive(
            &runs.path().join("b2"),
            s,
            &["errors"],
            &[],
            &[],
            "still-open",
        );
        assert_eq!(b2["reReview"]["unverified"], json!(0), "{b2}");
        assert_eq!(b2["reReview"]["cleared"], json!(1), "{b2}");
        assert!(b2["ledger"].as_array().unwrap().is_empty(), "{b2}");
    }
}

#[test]
fn failed_verifier_on_full_round_strips_stale_routed_skip_so_later_light_rescans_keep_prior() {
    let repo = repo_with_agents_md();
    let mut saf_low = low_agents_finding();
    saf_low["file"] = json!("src/lib.rs");
    saf_low["line"] = json!(1);
    saf_low["source"] = json!("errors");
    saf_low["ruleId"] = json!("SAF-001");
    saf_low["title"] = json!("unsafe invariant unchecked");

    // Finished light round stamps `routedSkip: true`, then full round re-reports it and its
    // verifier fails (`absorb_tracked` strips `routedSkip`): later finished light rounds + rescans
    // must NOT clear it!
    let runs = tempfile::tempdir().unwrap();
    let s = step::start(&StartOptions {
        light: true,
        ..at(repo.path(), runs.path(), "c1")
    })
    .unwrap();
    let c1 = drive(
        &runs.path().join("c1"),
        s,
        &["errors"],
        &[("errors", std::slice::from_ref(&saf_low))],
        &[],
        "still-open",
    );
    assert_eq!(c1["ledger"][0]["routedSkip"], json!(true), "{c1}");

    // Round 2 (full): `errors` re-reports SAF-001 Low alongside a confirmed Medium so the round
    // finishes INCOMPLETE (not `round_died`) with SAF-001's verifier dead (`verify-0` dropped).
    let medium = json!({
        "severity": "Medium", "title": "other issue", "file": "src/lib.rs", "line": 1,
        "why": "bad", "fix": "fix", "blastRadius": "", "source": "errors", "ruleId": "RS-M",
        "whereChecked": "", "harmLevel": "intent-unmet", "harm": "wrong"
    });
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 5 }\n");
    let s = step::start(&StartOptions {
        light: false,
        full_every: 1,
        ..at(repo.path(), runs.path(), "c2")
    })
    .unwrap();
    let c2 = drive(
        &runs.path().join("c2"),
        s,
        &["errors"],
        &[("errors", &[saf_low, medium])],
        &["verify-0"],
        "still-open",
    );
    assert!(
        c2["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{c2}"
    );
    let entry_row = c2["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["ruleId"] == json!("SAF-001"))
        .unwrap();
    assert!(
        entry_row.get("routedSkip").is_none(),
        "absorb_tracked must strip stale routedSkip after verifier failure: {entry_row}"
    );

    // Round 3 (finished light Rescan): clears `prior.incomplete` while keeping SAF-001 unverified.
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 6 }\n");
    let s = step::start(&StartOptions {
        light: true,
        full_every: 1,
        ..at(repo.path(), runs.path(), "c3")
    })
    .unwrap();
    let c3 = drive(
        &runs.path().join("c3"),
        s,
        &["errors"],
        &[],
        &[],
        "resolved",
    );
    assert_eq!(c3["reReview"]["unverified"], json!(1), "{c3}");

    // Round 4 (light Rescan after finished Round 3): MUST STILL keep SAF-001 unverified!
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 7 }\n");
    let s = step::start(&StartOptions {
        light: true,
        full_every: 1,
        ..at(repo.path(), runs.path(), "c4")
    })
    .unwrap();
    let c4 = drive(
        &runs.path().join("c4"),
        s,
        &["errors"],
        &[],
        &[],
        "resolved",
    );
    assert_eq!(c4["reReview"]["unverified"], json!(1), "{c4}");
    assert!(c4["reReview"].get("cleared").is_none(), "{c4}");
}

#[test]
fn sibling_unverified_priors_with_same_file_and_rule_are_not_dropped_when_one_is_rereported() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();

    // Round 1: two unverified Low findings in AGENTS.md under the SAME ruleId `INT-001`.
    let p0 = low_agents_finding(); // line 6
    let mut p1 = low_agents_finding();
    p1["line"] = json!(2);
    p1["title"] = json!("second stale claim in AGENTS.md");
    let s = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let r1 = drive(
        &runs.path().join("r1"),
        s,
        &["errors"],
        &[("intent", &[p0, p1.clone()])],
        &[],
        "still-open",
    );
    assert_eq!(r1["ledger"].as_array().unwrap().len(), 2, "{r1}");

    // Round 2 (whole-branch Rescan): line 6 is fixed, line 2 is still reported by `intent`.
    // Neither unverified sibling may be dropped while `(AGENTS.md, INT-001)` is still reported.
    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\nstill stale\nline 3\nline 4\nline 5\naccurate claim\n",
    );
    let s = step::start(&StartOptions {
        full_every: 1,
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    let done = drive(
        &runs.path().join("r2"),
        s,
        &["errors"],
        &[("intent", &[p1])],
        &[],
        "still-open",
    );
    assert_eq!(done["reReview"]["unverified"], json!(2), "{done}");
    assert!(done["reReview"].get("cleared").is_none(), "{done}");
    assert_eq!(done["ledger"].as_array().unwrap().len(), 2, "{done}");
}

/// Drives a run until it pauses at `Phase::Match` (`match-judge`), emitting `kept` from `intent`.
fn drive_to_match_judge(run_dir: &Path, mut s: Value, kept: &Value) -> Value {
    let by_lens = [("intent", std::slice::from_ref(kept))];
    while s["done"] == json!(false) && ids(&s) != ["match-judge"] {
        let mut answers = Map::new();
        for id in ids(&s) {
            let a = if id.starts_with("scout-") {
                scout("small", &["errors"])
            } else {
                assert!(
                    id.starts_with("lens-"),
                    "unexpected task before match-judge: {id}"
                );
                lens_answer(&id, &by_lens)
            };
            answers.insert(id, a);
        }
        s = submit(run_dir, Value::Object(answers));
    }
    assert_eq!(
        ids(&s),
        ["match-judge"],
        "expected pause at Phase::Match: {s}"
    );
    s
}

/// Active decisions for the `Phase::Match` test: an exact match for the stale `INT-001` prior
/// (at line 6) and a near-miss for `INT-002` (forcing `Phase::Match`).
fn match_phase_decisions(head: &str) -> Value {
    json!([
        {
            "kind": "decision", "title": "stale claim in AGENTS.md", "body": "kept intentionally",
            "scope": AGENTS_MD, "author": "owner", "date": "2026-05-01", "commit": head,
            "line": 6, "lens": "intent"
        },
        {
            "kind": "decision", "title": "doc drift in AGENTS.md", "body": "minor wording is fine",
            "scope": AGENTS_MD, "author": "owner", "date": "2026-05-01", "commit": head
        }
    ])
}

/// Stops `run_dir` on a usage limit at `Phase::Match` and asserts `Cleared` is restored to
/// `Unverified` in both the stopped INCOMPLETE report and the incomplete `round.json` link.
fn assert_limit_stop_restores_cleared(run_dir: &Path) {
    let stopped = step::submit_with(
        run_dir,
        None,
        &step::Said {
            limit: Some("account usage limit reached"),
            ..step::Said::default()
        },
    )
    .unwrap();
    assert!(
        stopped["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{stopped}"
    );
    assert!(stopped["reReview"].get("cleared").is_none(), "{stopped}");
    assert_eq!(stopped["reReview"]["unverified"], json!(2), "{stopped}");
    assert!(report(&stopped).contains("Carried unverified"));
    let link: Value =
        serde_json::from_str(&std::fs::read_to_string(run_dir.join("round.json")).unwrap())
            .unwrap();
    let link_rows = link["ledger"].as_array().unwrap();
    assert_eq!(link_rows.len(), 2, "{link_rows:?}");
    assert!(link_rows.iter().all(|r| r["disposition"] == json!("open")));
}

#[test]
fn clear_runs_before_memory_match_survives_resume_and_restores_on_limit_stop() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();

    // Round 1: two unverified Low findings on AGENTS.md under different rules:
    // INT-001 (stale, fixed before R2) and INT-002 (still present, re-reported in R2).
    let stale = low_agents_finding();
    let mut kept = low_agents_finding();
    kept["line"] = json!(12);
    kept["ruleId"] = json!("INT-002");
    kept["title"] = json!("second doc drift in AGENTS.md");
    let s = step::start(&at(repo.path(), runs.path(), "r1")).unwrap();
    let r1 = drive(
        &runs.path().join("r1"),
        s,
        &["errors"],
        &[("intent", &[stale, kept.clone()])],
        &[],
        "still-open",
    );
    assert_eq!(r1["ledger"].as_array().unwrap().len(), 2, "{r1}");

    commit(
        repo.path(),
        AGENTS_MD,
        "# Contracts\n\nline 3\nline 4\nline 5\naccurate claim\n7\n8\n9\n10\n11\nstill drifted\n",
    );
    let head = common::remembered::git_out(repo.path(), &["rev-parse", "HEAD"]);
    let second_run = runs.path().join("r2");
    let start = step::start(&StartOptions {
        full_every: 1,
        prior_decisions: Some(Ok(match_phase_decisions(&head))),
        ..at(repo.path(), runs.path(), "r2")
    })
    .unwrap();
    drive_to_match_judge(&second_run, start, &kept);
    assert_limit_stop_restores_cleared(&second_run);

    // Resume from serialized state.json and reject every disputed pair.
    let resumed = step::submit_with(
        &second_run,
        None,
        &step::Said {
            resume: true,
            ..step::Said::default()
        },
    )
    .unwrap();
    assert_eq!(ids(&resumed), ["match-judge"], "{resumed}");
    let verdicts: Vec<Value> = (0..4)
        .map(|pair| {
            json!({"pair": pair, "same": false, "violates": false, "why": "different issue"})
        })
        .collect();
    let done = submit(&second_run, json!({"match-judge": {"verdicts": verdicts}}));
    assert_eq!(done["done"], json!(true), "{done}");

    // (a) Stale INT-001 cleared BEFORE memory.apply (not wedged into SetAside/rejected),
    // (b) re-reported INT-002 survived Phase::Match resume untouched as unverified.
    assert_eq!(done["reReview"]["cleared"], json!(1), "{done}");
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    let rows = done["ledger"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        1,
        "only re-reported INT-002 remains in ledger: {rows:?}"
    );
    assert_eq!(rows[0]["ruleId"], json!("INT-002"));
    assert_eq!(rows[0]["disposition"], json!("open"));
    assert_eq!(rows[0]["tier"], json!("unverified"));
    assert!(
        !report(&done).contains("Rejected before"),
        "stale prior must not be wedged into Rejected before:\n{}",
        report(&done)
    );
}
