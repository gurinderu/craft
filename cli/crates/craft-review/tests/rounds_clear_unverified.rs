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
                // Task ids look like `lens-<profile>-<lens>-r<n>`.
                let parts: Vec<&str> = id.split('-').collect();
                let r1 = id.ends_with("-r1");
                let lens_name = parts[2..parts.len() - 1].join("-");
                let found = if r1 {
                    by_lens
                        .iter()
                        .find(|(k, _)| *k == lens_name)
                        .map_or(&[][..], |(_, v)| *v)
                } else {
                    &[][..]
                };
                lens(&lens_name, found)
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
fn unverified_low_prior_is_cleared_on_delta_when_file_edited_and_lens_runs_cleanly() {
    let repo = repo_with_agents_md();
    let runs = tempfile::tempdir().unwrap();
    round_one_unverified_low(repo.path(), runs.path());

    // Author fixes crates/k8s-contracts/AGENTS.md:6; Round 2 is a normal delta round.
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
    assert_eq!(done["reReview"]["unverified"], json!(0), "{done}");
    assert!(
        done["ledger"].as_array().unwrap().is_empty(),
        "cleared unverified Low must leave ledger empty: {}",
        done["ledger"]
    );
    assert!(!report(&done).contains("Carried unverified"));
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
