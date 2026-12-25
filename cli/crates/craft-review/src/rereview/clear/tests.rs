use serde_json::{Value, json};

use super::{clear_unverified, restore_cleared};
use crate::coverage::Exit;
use crate::ledger::LedgerRow;
use crate::profile::Profile;
use crate::prompts::ReScope;
use crate::read::{ReadEntry, ReadFile};
use crate::rereview::{
    Fate, PriorFinding, PriorRun, Tracked, absorb_tracked, ledger, unchanged::Unchanged,
};
use crate::state::{RunState, STATE_VERSION};

const AGENTS: &str = "crates/k8s-contracts/AGENTS.md";

fn run_with(priors: Vec<PriorFinding>, entries: Vec<ReadEntry>) -> RunState {
    let mut s: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {
            "repo": "/repo", "base": "origin/main", "spec": "",
            "craftRoot": null, "craftVersion": null, "reReview": "rescan"
        },
        "diff": {"base": "origin/main", "mergeBase": "mb", "head": "h2", "dirty": false, "files": [AGENTS], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    s.chain.round = 2;
    s.chain.prior = Some(PriorRun {
        dir: "/r1".into(),
        round: 1,
        head: "h1".into(),
        ..PriorRun::default()
    });
    s.chain.priors = priors;
    s.read.entries = entries;
    s
}

fn prior(file: &str, severity: &str, source: &str, fate: Fate) -> PriorFinding {
    let mut kept = serde_json::Map::new();
    kept.insert(crate::verify::ROUTED_SKIP.into(), json!(true));
    PriorFinding {
        row: LedgerRow {
            file: file.into(),
            line: 6,
            severity: severity.into(),
            tier: "unverified".into(),
            disposition: "open".into(),
            source: source.into(),
            rule_id: "INT-001".into(),
            title: "stale doc".into(),
            why: "old".into(),
            kept,
            ..LedgerRow::default()
        },
        fate,
        located: false,
        contradicts: None,
    }
}

fn unmarked_prior(file: &str, severity: &str, source: &str, fate: Fate) -> PriorFinding {
    let mut p = prior(file, severity, source, fate);
    p.row.kept.remove(crate::verify::ROUTED_SKIP);
    p
}

fn entry(profile: &str, lens: &str, files: &[&str], complete: bool) -> ReadEntry {
    ReadEntry {
        profile: profile.into(),
        lens: lens.into(),
        task: format!("lens-{profile}-{lens}-r1"),
        round: 1,
        files: files
            .iter()
            .map(|p| ReadFile {
                path: (*p).into(),
                ..ReadFile::default()
            })
            .collect(),
        complete,
        ..ReadEntry::default()
    }
}

#[test]
fn clears_stale_unverified_low_when_originating_lens_read_file_cleanly() {
    let profiles = Profile::all().unwrap();
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![entry("general", "intent", &[AGENTS], true)],
    );

    clear_unverified(&mut run, &profiles, &Tracked::default());

    assert_eq!(run.chain.priors[0].fate, Fate::Cleared);
    assert_eq!(run.chain.cleared(), 1);
    assert_eq!(run.chain.tally(), [0, 0, 0, 0, 0, 0]);
    assert!(ledger(&run.chain, &[]).is_empty());
    // An incomplete round conservatively keeps even a Cleared prior open.
    let incomplete = crate::rereview::interrupted::finished_ledger(&run.chain, &[], &[]);
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0].disposition, "open");
    // restore_cleared reverts Cleared -> Unverified without touching other fates.
    run.chain
        .priors
        .push(prior("src/lib.rs", "Medium", "errors", Fate::StillOpen));
    restore_cleared(&mut run.chain);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::StillOpen);
    assert_eq!(run.chain.cleared(), 0);
}

#[test]
fn does_not_clear_on_incomplete_narrowed_unknown_profile_hole_wrong_lens_or_wrong_file() {
    let profiles = Profile::all().unwrap();

    // Incomplete entry alone.
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![entry("general", "intent", &[AGENTS], false)],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Round 1 complete, round 2 incomplete -> must NOT clear (tests `all` vs `any`).
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![
            entry("general", "intent", &[AGENTS], true),
            entry("general", "intent", &[AGENTS], false),
        ],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Narrowed entry (`!e.since.is_empty()`) alone or mixed with an unnarrowed entry -> must NOT clear.
    let mut narrowed = entry("general", "intent", &[AGENTS], true);
    narrowed.since = "abc123".into();
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![narrowed.clone()],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![entry("general", "intent", &[AGENTS], true), narrowed],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Entry whose dispatch left a hole (`run.rounds.left_hole`) -> must NOT clear.
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![entry("general", "intent", &[AGENTS], true)],
    );
    run.rounds.expected = vec!["general:intent".into()];
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Unknown profile -> fail closed (must NOT clear).
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![entry("unknown-profile", "intent", &[AGENTS], true)],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Different lens ran cleanly over the same file.
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![entry("general", "security", &[AGENTS], true)],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Same lens ran cleanly, but over a different file.
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        vec![entry("general", "intent", &["README.md"], true)],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Per-file `general:correctness` does not read prose (`AGENTS.md`), even if listed in files.
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "correctness", Fate::Unverified)],
        vec![entry("general", "correctness", &[AGENTS, "a.py"], true)],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
}

#[test]
fn depth_routing_protects_unmarked_verifiable_priors_on_both_light_and_full_rescans() {
    let profiles = Profile::all().unwrap();
    let entries = vec![
        entry("general", "intent", &[AGENTS], true),
        entry("rust", "errors", &["src/lib.rs"], true),
        entry("rust", "tests", &["src/lib.rs"], true),
    ];

    let mut saf_low = unmarked_prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    saf_low.row.rule_id = "SAF-001".into();

    let mut fp_low = unmarked_prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    fp_low.row.kept.insert("harmLevel".into(), json!("outage"));

    let mut metric_low = unmarked_prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    metric_low
        .row
        .kept
        .insert("metrics".into(), json!({"loc": 200}));

    // A plain Low WITHOUT `routedSkip` and WITHOUT `verifyOwed` (e.g. left by a pre-verify stop)
    // retires cleanly on rescan (never wedged), whereas a plain Low WITH `verifyOwed: true` (e.g.
    // a failed-verifier Medium capped to Low by `finalize_in`) must NEVER be cleared!
    let pre_verify_plain_low = unmarked_prior(AGENTS, "Low", "intent", Fate::Unverified);
    let mut owed_capped_low = unmarked_prior(AGENTS, "Low", "intent", Fate::Unverified);
    owed_capped_low
        .row
        .kept
        .insert(crate::verify::VERIFY_OWED.into(), json!(true));

    for light in [true, false] {
        let mut run = run_with(
            vec![
                saf_low.clone(),
                fp_low.clone(),
                metric_low.clone(),
                owed_capped_low.clone(),
                pre_verify_plain_low.clone(),
            ],
            entries.clone(),
        );
        run.light = light;
        clear_unverified(&mut run, &profiles, &Tracked::default());
        assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
        assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
        assert_eq!(run.chain.priors[2].fate, Fate::Unverified);
        assert_eq!(run.chain.priors[3].fate, Fate::Unverified);
        assert_eq!(run.chain.priors[4].fate, Fate::Cleared);
    }

    // 2. Medium and promised weak-assertion Low are NEVER cleared even if stamped `routedSkip`.
    let medium = prior("src/lib.rs", "Medium", "errors", Fate::Unverified);
    let mut promised_low = prior("src/lib.rs", "Low", "tests", Fate::Unverified);
    promised_low
        .row
        .kept
        .insert("testGap".into(), json!("weak-assertion"));
    promised_low
        .row
        .kept
        .insert("regression".into(), json!("allows bypass"));
    let mut run = run_with(vec![medium, promised_low], entries);
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
}

#[test]
fn routed_skip_retires_after_finished_round_and_is_blocked_after_incomplete() {
    let profiles = Profile::all().unwrap();
    let entries = vec![
        entry("general", "intent", &[AGENTS], true),
        entry("rust", "errors", &["src/lib.rs"], true),
    ];

    let mut saf_skipped = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    saf_skipped.row.rule_id = "SAF-001".into();
    let mut fp_skipped = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    fp_skipped
        .row
        .kept
        .insert("harmLevel".into(), json!("outage"));
    fp_skipped
        .row
        .kept
        .insert(crate::verify::ROUTED_SKIP.into(), json!(true));
    let mut metric_skipped = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    metric_skipped
        .row
        .kept
        .insert("metrics".into(), json!({"loc": 200}));
    metric_skipped
        .row
        .kept
        .insert(crate::verify::ROUTED_SKIP.into(), json!(true));

    // After a FINISHED light round (`routedSkip: true`), both light and full rescans clear them.
    for light in [true, false] {
        let mut run = run_with(
            vec![
                saf_skipped.clone(),
                fp_skipped.clone(),
                metric_skipped.clone(),
            ],
            entries.clone(),
        );
        run.light = light;
        clear_unverified(&mut run, &profiles, &Tracked::default());
        assert_eq!(run.chain.priors[0].fate, Fate::Cleared);
        assert_eq!(run.chain.priors[1].fate, Fate::Cleared);
        assert_eq!(run.chain.priors[2].fate, Fate::Cleared);
    }

    // After INCOMPLETE prior (`prior.incomplete`): NEVER drops full-depth verifiable Lows (neither
    // unmarked nor stamped `routedSkip`) nor `verifyOwed` capped Lows, DOES clear plain Low
    // (whether marked `routedSkip` or left unmarked by a pre-verify stop).
    let mut saf_unmarked = unmarked_prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    saf_unmarked.row.rule_id = "SAF-001".into();
    let mut owed_plain = unmarked_prior(AGENTS, "Low", "intent", Fate::Unverified);
    owed_plain
        .row
        .kept
        .insert(crate::verify::VERIFY_OWED.into(), json!(true));
    let plain_unmarked = unmarked_prior(AGENTS, "Low", "intent", Fate::Unverified);
    let mut after_inc = run_with(
        vec![saf_unmarked, saf_skipped, owed_plain, plain_unmarked],
        entries,
    );
    after_inc.chain.prior.as_mut().unwrap().incomplete = true;
    clear_unverified(&mut after_inc, &profiles, &Tracked::default());
    assert_eq!(after_inc.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(after_inc.chain.priors[1].fate, Fate::Unverified);
    assert_eq!(after_inc.chain.priors[2].fate, Fate::Unverified);
    assert_eq!(after_inc.chain.priors[3].fate, Fate::Cleared);
}

#[test]
fn settle_run_and_stopped_stamp_routed_skip_and_verify_owed() {
    // 1. `settle_run` stamps `routedSkip: true` on skipped Lows and `verifyOwed: true` on a
    // failed-verifier Medium even after `finalize_in` caps its severity to Low.
    let mut settle = run_with(vec![], vec![]);
    settle.light = true;
    settle.findings = vec![json!({
        "file": "src/lib.rs", "line": 1, "ruleId": "SAF-001", "title": "unsafe invariant",
        "severity": "Low", "source": "errors", "why": "unchecked"
    })];
    crate::verify::settle_run(&mut settle);
    assert_eq!(settle.settled[0][crate::verify::ROUTED_SKIP], json!(true));
    assert!(settle.settled[0].get(crate::verify::VERIFY_OWED).is_none());

    let mut failed_med = run_with(vec![], vec![]);
    failed_med.findings = vec![json!({
        "file": "src/lib.rs", "line": 2, "ruleId": "INT-001", "title": "self-healing med",
        "severity": "Medium", "source": "intent", "why": "w", "harmLevel": "self-healing"
    })];
    let mut task = crate::state::Task::new(
        "verify-batch-0".into(),
        "verify-batch".into(),
        String::new(),
        crate::agent::Model::Sonnet,
        json!({}),
        crate::state::TaskKind::VerifyBatch { findings: vec![0] },
    );
    task.state = crate::state::TaskState::Failed;
    task.error = Some("dead".into());
    failed_med.tasks = vec![task];
    crate::verify::settle_run(&mut failed_med);
    assert_eq!(failed_med.settled[0]["severity"], json!("Low"));
    assert_eq!(
        failed_med.settled[0][crate::verify::VERIFY_OWED],
        json!(true)
    );

    // 2. `verify::stood` on a pre-verify stop stamps `verifyOwed: true` on owed Medium findings
    // (even after `finalize_in` caps to Low) and leaves plain Low without `verifyOwed`.
    let mut pre_stop = run_with(vec![], vec![]);
    pre_stop.phase = crate::state::Phase::Dedup;
    pre_stop.findings = vec![
        json!({"file": "src/lib.rs", "line": 2, "ruleId": "INT-001", "title": "med stopped",
               "severity": "Medium", "source": "intent", "why": "w", "harmLevel": "self-healing"}),
        json!({"file": "src/lib.rs", "line": 3, "ruleId": "INT-002", "title": "plain low stopped",
               "severity": "Low", "source": "intent", "why": "w", "harmLevel": "self-healing"}),
    ];
    crate::verify::stood(&mut pre_stop);
    assert_eq!(pre_stop.settled[0][crate::verify::VERIFY_OWED], json!(true));
    assert!(
        pre_stop.settled[1]
            .get(crate::verify::VERIFY_OWED)
            .is_none()
    );
}

#[test]
fn take_unjudged_and_absorb_tracked_maintain_routed_skip_and_verify_owed() {
    let profiles = Profile::all().unwrap();
    let entries = vec![entry("rust", "errors", &["src/lib.rs"], true)];

    // 1. `take_unjudged` strips BOTH `routedSkip` and `verifyOwed` from handed finding & row.kept.
    let mut saf_skipped = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    saf_skipped.row.rule_id = "SAF-001".into();
    saf_skipped
        .row
        .kept
        .insert(crate::verify::VERIFY_OWED.into(), json!(true));
    let mut chain = run_with(vec![saf_skipped.clone()], entries.clone()).chain;
    let (taken, _) = crate::rereview::take_unjudged(&mut chain, false);
    assert_eq!(taken.len(), 1);
    assert!(taken[0].get(crate::verify::ROUTED_SKIP).is_none());
    assert!(taken[0].get(crate::verify::VERIFY_OWED).is_none());
    assert!(
        !chain.priors[0]
            .row
            .kept
            .contains_key(crate::verify::ROUTED_SKIP)
    );
    assert!(
        !chain.priors[0]
            .row
            .kept
            .contains_key(crate::verify::VERIFY_OWED)
    );

    // 4. `absorb_tracked` strips `routedSkip` and copies `verifyOwed` when tracking an owed
    // unverified finding, while preserving `routedSkip` when tracking a skipped finding.
    let mut run_failed = run_with(vec![saf_skipped.clone()], entries.clone());
    run_failed.chain.priors[0]
        .row
        .kept
        .remove(crate::verify::VERIFY_OWED);
    let mut failed_finding = vec![json!({
        "file": "src/lib.rs", "line": 6, "ruleId": "SAF-001", "title": "stale doc",
        "severity": "Low", "tier": "unverified", "source": "errors", "verifyOwed": true
    })];
    drop(absorb_tracked(&mut run_failed.chain, &mut failed_finding));
    assert!(
        !run_failed.chain.priors[0]
            .row
            .kept
            .contains_key(crate::verify::ROUTED_SKIP)
    );
    assert_eq!(
        run_failed.chain.priors[0]
            .row
            .kept
            .get(crate::verify::VERIFY_OWED),
        Some(&json!(true))
    );
    clear_unverified(&mut run_failed, &profiles, &Tracked::default());
    assert_eq!(run_failed.chain.priors[0].fate, Fate::Unverified);

    let mut run_still_skipped = run_with(vec![saf_skipped], entries);
    let mut skipped_finding = vec![json!({
        "file": "src/lib.rs", "line": 6, "ruleId": "SAF-001", "title": "stale doc",
        "severity": "Low", "tier": "unverified", "source": "errors", "routedSkip": true
    })];
    drop(absorb_tracked(
        &mut run_still_skipped.chain,
        &mut skipped_finding,
    ));
    assert_eq!(
        run_still_skipped.chain.priors[0]
            .row
            .kept
            .get(crate::verify::ROUTED_SKIP),
        Some(&json!(true))
    );
}

#[test]
fn tracker_never_collapses_verifiable_finding_onto_less_verifiable_prior() {
    let profiles = Profile::all().unwrap();
    let entries = vec![entry("rust", "errors", &["src/lib.rs"], true)];

    // 1. Plain Low prior (line 10) + failure-path outage Low prior (line 50) sharing `(src/lib.rs,
    // ERR-003)`: re-reported outage Low at line 20 (closer to line 10!) MUST track onto the
    // verifiable outage Low prior (index 1) and strip its `routedSkip`, NOT onto the plain Low!
    let mut plain = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    plain.row.line = 10;
    plain.row.rule_id = "ERR-003".into();
    plain.row.title = "plain error remark".into();
    plain
        .row
        .kept
        .insert(crate::verify::ROUTED_SKIP.into(), json!(true));
    let mut outage = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    outage.row.line = 50;
    outage.row.rule_id = "ERR-003".into();
    outage.row.title = "outage error path".into();
    outage.row.kept.insert("harmLevel".into(), json!("outage"));
    outage
        .row
        .kept
        .insert(crate::verify::ROUTED_SKIP.into(), json!(true));

    let mut run = run_with(vec![plain.clone(), outage.clone()], entries.clone());
    let mut settled = vec![json!({
        "file": "src/lib.rs", "line": 20, "ruleId": "ERR-003", "title": "outage error path still broken",
        "severity": "Low", "tier": "unverified", "source": "errors", "harmLevel": "outage"
    })];
    drop(absorb_tracked(&mut run.chain, &mut settled));
    assert!(run.chain.priors[1].row.why.contains("still broken"));
    assert!(!run.chain.priors[0].row.why.contains("still broken"));
    assert!(
        !run.chain.priors[1]
            .row
            .kept
            .contains_key(crate::verify::ROUTED_SKIP)
    );
    assert_eq!(settled[0]["ledgerDupOfUnverifiedPrior"], json!(true));

    // 2. When only a plain Low prior exists, a failed-verifier High finding at the same
    // `(file, ruleId)` keeps its OWN row (`LEDGER_DUP` absent) rather than collapsing onto it.
    let mut run_high = run_with(vec![plain], entries.clone());
    let mut high_failed = vec![json!({
        "file": "src/lib.rs", "line": 10, "ruleId": "ERR-003", "title": "real high bug",
        "severity": "High", "tier": "unverified", "source": "errors"
    })];
    let (_, tracked) = absorb_tracked(&mut run_high.chain, &mut high_failed);
    assert!(high_failed[0].get("ledgerDupOfUnverifiedPrior").is_none());
    clear_unverified(&mut run_high, &profiles, &tracked);
    let rows = ledger(&run_high.chain, &high_failed);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].severity, "High");

    // 3. A failed-verifier High finding does NOT collapse onto a full-only verifiable Low prior
    // (`outage`) OR onto a Medium unverified prior (`sev_rank` check).
    let mut run_light_v = run_with(vec![outage], entries.clone());
    let mut high_over_outage = vec![json!({
        "file": "src/lib.rs", "line": 50, "ruleId": "ERR-003", "title": "escalated to high",
        "severity": "High", "tier": "unverified", "source": "errors"
    })];
    drop(absorb_tracked(
        &mut run_light_v.chain,
        &mut high_over_outage,
    ));
    assert!(
        high_over_outage[0]
            .get("ledgerDupOfUnverifiedPrior")
            .is_none()
    );

    let mut med = unmarked_prior("src/lib.rs", "Medium", "errors", Fate::Unverified);
    med.row.rule_id = "ERR-003".into();
    let mut run_med = run_with(vec![med], entries);
    let mut high_over_med = vec![json!({
        "file": "src/lib.rs", "line": 80, "ruleId": "ERR-003", "title": "high bug",
        "severity": "High", "tier": "unverified", "source": "errors"
    })];
    drop(absorb_tracked(&mut run_med.chain, &mut high_over_med));
    assert!(high_over_med[0].get("ledgerDupOfUnverifiedPrior").is_none());
}

#[test]
fn interrupted_finished_ledger_handles_dropped_row_routed_skip_owed_and_escalation() {
    let mut dropped_failed = prior("src/lib.rs", "Low", "errors", Fate::Unverified).row;
    dropped_failed.rule_id = "SAF-001".into();
    dropped_failed.title = "unsafe invariant unchecked".into();
    let mut dropped_skipped = prior("src/other.rs", "Low", "errors", Fate::Unverified).row;
    dropped_skipped.rule_id = "SAF-001".into();
    dropped_skipped.title = "still deliberately skipped".into();
    let mut dropped_escalated = prior("src/esc.rs", "Low", "errors", Fate::Unverified).row;
    dropped_escalated.rule_id = "ERR-003".into();
    dropped_escalated.title = "escalated failure path".into();
    let chain = crate::rereview::Chain {
        dropped: vec![dropped_failed, dropped_skipped, dropped_escalated],
        ..crate::rereview::Chain::default()
    };
    let settled = vec![
        // Matches `dropped_failed` without `routedSkip` and with `verifyOwed: true` -> strip
        // `routedSkip` and set `verifyOwed: true` on dropped row.
        json!({
            "file": "src/lib.rs", "line": 1, "ruleId": "SAF-001",
            "title": "unsafe invariant unchecked", "severity": "Low", "tier": "unverified",
            "source": "errors", "verifyOwed": true
        }),
        // Matches `dropped_skipped` WITH `routedSkip: true` -> preserve `routedSkip: true`.
        json!({
            "file": "src/other.rs", "line": 1, "ruleId": "SAF-001",
            "title": "still deliberately skipped", "severity": "Low", "tier": "unverified",
            "source": "errors", "routedSkip": true
        }),
        // Matches `dropped_escalated` at HIGHER severity (`High`) -> supersedes dropped Low row!
        json!({
            "file": "src/esc.rs", "line": 1, "ruleId": "ERR-003",
            "title": "escalated failure path", "severity": "High", "tier": "unverified",
            "source": "errors", "verifyOwed": true
        }),
    ];
    let rows = crate::rereview::interrupted::finished_ledger(&chain, &settled, &[]);
    assert_eq!(rows.len(), 3, "{rows:?}");
    let row_for = |file: &str| rows.iter().find(|r| r.file == file).unwrap();
    assert!(
        !row_for("src/lib.rs")
            .kept
            .contains_key(crate::verify::ROUTED_SKIP)
    );
    assert_eq!(
        row_for("src/lib.rs").kept.get(crate::verify::VERIFY_OWED),
        Some(&json!(true))
    );
    assert_eq!(
        row_for("src/other.rs").kept.get(crate::verify::ROUTED_SKIP),
        Some(&json!(true))
    );
    assert_eq!(row_for("src/esc.rs").severity, "High");
    assert_eq!(
        row_for("src/esc.rs").kept.get(crate::verify::VERIFY_OWED),
        Some(&json!(true))
    );
}

#[test]
fn finish_restores_cleared_priors_when_run_ends_incomplete() {
    let dir = crate::gate::tests::private_tmp::tempdir().unwrap();
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Cleared)],
        vec![entry("general", "intent", &[AGENTS], true)],
    );
    run.not_run.push("post-settle failure".into());
    crate::phases::finish(dir.path(), &mut run).unwrap();
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.cleared(), 0);
    assert_eq!(run.chain.ledger.len(), 1);
    assert_eq!(run.chain.ledger[0].disposition, "open");
    let step = crate::finished::step(dir.path(), &run, run.verdict.as_deref().unwrap());
    assert!(step["reReview"].get("cleared").is_none(), "{step}");
    assert_eq!(step["reReview"]["unverified"], json!(1), "{step}");
}

#[test]
fn sibling_priors_with_same_file_and_rule_stay_kept_and_tracker_prefers_closest_line() {
    let profiles = Profile::all().unwrap();
    let entries = vec![entry("general", "intent", &[AGENTS], true)];

    let mut p0 = prior(AGENTS, "Low", "intent", Fate::Unverified);
    p0.row.line = 10;
    p0.row.title = "fixed doc claim".into();
    let mut p1 = prior(AGENTS, "Low", "intent", Fate::Unverified);
    p1.row.line = 50;
    p1.row.title = "unfixed doc claim".into();
    let mut other_rule = prior(AGENTS, "Low", "intent", Fate::Unverified);
    other_rule.row.line = 80;
    other_rule.row.rule_id = "INT-002".into();

    // Lens re-reports line 50 -> tracker attaches to P1 (closest line!), and BOTH P0 and P1 stay
    // kept because `(AGENTS, INT-001)` is still reported, while `INT-002` is cleared.
    let mut run = run_with(
        vec![p0.clone(), p1.clone(), other_rule.clone()],
        entries.clone(),
    );
    let mut settled = vec![json!({
        "file": AGENTS, "line": 50, "ruleId": "INT-001", "title": "unfixed doc claim",
        "severity": "Low", "tier": "unverified", "source": "intent"
    })];
    let (_, tracked) = absorb_tracked(&mut run.chain, &mut settled);
    assert!(
        run.chain.priors[1].row.why.contains("unfixed doc claim"),
        "closest-line prior P1 should receive the absorbed repeat: {:?}",
        run.chain.priors
    );
    assert!(!run.chain.priors[0].row.why.contains("unfixed doc claim"));
    clear_unverified(&mut run, &profiles, &tracked);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[2].fate, Fate::Cleared);

    // When a reworded title and line shift make `f` attach to P0 (line 12 closer to 10 than 50),
    // P1 is STILL not dropped because `(AGENTS, INT-001)` is held via `ledger::repeats`.
    let mut run = run_with(vec![p0, p1, other_rule], entries);
    let mut settled = vec![json!({
        "file": AGENTS, "line": 12, "ruleId": "INT-001", "title": "still unfixed doc claim",
        "severity": "Low", "tier": "unverified", "source": "intent"
    })];
    let (_, tracked) = absorb_tracked(&mut run.chain, &mut settled);
    assert!(
        run.chain.priors[0]
            .row
            .why
            .contains("still unfixed doc claim")
    );
    assert!(
        !run.chain.priors[1]
            .row
            .why
            .contains("still unfixed doc claim")
    );
    clear_unverified(&mut run, &profiles, &tracked);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[2].fate, Fate::Cleared);
}

#[test]
fn ruleless_overlapping_siblings_prefer_exact_title_and_never_drop_unfixed_sibling() {
    let profiles = Profile::all().unwrap();
    let entries = vec![entry("general", "intent", &[AGENTS], true)];

    // Ruleless overlapping siblings (`ruleId: ""`): P0 line 10 "missing context on read error"
    // (fixed), P1 line 50 "missing context on write error" (unfixed, shifted to line 14).
    // (a) Exact title match attaches to P1 (not P0 despite closer line) and keeps both overlapping
    // siblings while clearing an unrelated ruleless sibling `r_other`.
    let mut r0 = prior(AGENTS, "Low", "intent", Fate::Unverified);
    r0.row.rule_id = String::new();
    r0.row.line = 10;
    r0.row.title = "missing context on read error".into();
    let mut r1 = prior(AGENTS, "Low", "intent", Fate::Unverified);
    r1.row.rule_id = String::new();
    r1.row.line = 50;
    r1.row.title = "missing context on write error".into();
    let mut r_other = prior(AGENTS, "Low", "intent", Fate::Unverified);
    r_other.row.rule_id = String::new();
    r_other.row.line = 80;
    r_other.row.title = "delta epsilon zeta".into();
    let mut run = run_with(
        vec![r0.clone(), r1.clone(), r_other.clone()],
        entries.clone(),
    );
    let mut settled = vec![json!({
        "file": AGENTS, "line": 14, "ruleId": "", "title": "missing context on write error",
        "severity": "Low", "tier": "unverified", "source": "intent"
    })];
    let (_, tracked) = absorb_tracked(&mut run.chain, &mut settled);
    assert!(
        run.chain.priors[1]
            .row
            .why
            .contains("missing context on write error")
    );
    assert!(
        !run.chain.priors[0]
            .row
            .why
            .contains("missing context on write error")
    );
    clear_unverified(&mut run, &profiles, &tracked);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[2].fate, Fate::Cleared);

    // (b) Reworded title matching both ruleless siblings attaches to P0 (closer line), yet P1 is
    // STILL kept via `ledger::repeats`, while unrelated `r_other` is cleared.
    let mut run = run_with(vec![r0, r1, r_other], entries);
    let mut settled = vec![json!({
        "file": AGENTS, "line": 14, "ruleId": "", "title": "missing context on error path",
        "severity": "Low", "tier": "unverified", "source": "intent"
    })];
    let (_, tracked) = absorb_tracked(&mut run.chain, &mut settled);
    assert!(
        run.chain.priors[0]
            .row
            .why
            .contains("missing context on error path")
    );
    clear_unverified(&mut run, &profiles, &tracked);
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[2].fate, Fate::Cleared);
}

#[test]
fn does_not_clear_set_aside_non_unverified_tool_sourceless_pathless_or_partial_multilens() {
    let profiles = Profile::all().unwrap();
    let entries = vec![
        entry("general", "intent", &[AGENTS], true),
        entry("rust", "errors", &["src/lib.rs"], true),
    ];

    // Author-set-aside unverified prior (`rejected`) -> untouched.
    let mut rejected = prior(AGENTS, "Low", "intent", Fate::Unverified);
    rejected.row.disposition = "rejected".into();
    let mut run = run_with(vec![rejected], entries.clone());
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Non-Unverified fate (`StillOpen`) -> untouched.
    let mut run = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::StillOpen)],
        entries.clone(),
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::StillOpen);

    // Tool-sourced prior (even if a lens is also in `sources`) -> untouched.
    let mut tool_prior = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    tool_prior.row.sources = Some(vec![Value::from("clippy"), Value::from("errors")]);
    let mut run = run_with(vec![tool_prior], entries.clone());
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);

    // Empty file path or empty source -> untouched.
    let mut run = run_with(
        vec![
            prior("", "Low", "intent", Fate::Unverified),
            prior(AGENTS, "Low", "", Fate::Unverified),
        ],
        entries.clone(),
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);

    // Multi-lens unverified Low: only cleared when ALL originating lenses read cleanly.
    let mut multi = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    multi.row.sources = Some(vec![Value::from("errors"), Value::from("intent")]);
    let mut run = run_with(vec![multi], entries);
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    run.read
        .entries
        .push(entry("rust", "intent", &["src/lib.rs"], true));
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Cleared);
}

#[test]
fn does_not_clear_on_non_rescan_unchained_unchanged_exited_or_subdirectory_runs() {
    let profiles = Profile::all().unwrap();
    let entries = vec![entry("general", "intent", &[AGENTS], true)];

    for scope in [ReScope::First, ReScope::Fixes] {
        let mut non_rescan = run_with(
            vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
            entries.clone(),
        );
        non_rescan.context.re_review = scope;
        clear_unverified(&mut non_rescan, &profiles, &Tracked::default());
        assert_eq!(non_rescan.chain.priors[0].fate, Fate::Unverified);
    }

    let mut unchained = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        entries.clone(),
    );
    unchained.chain.prior = None;
    clear_unverified(&mut unchained, &profiles, &Tracked::default());
    assert_eq!(unchained.chain.priors[0].fate, Fate::Unverified);

    let mut unchanged = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        entries.clone(),
    );
    unchanged.chain.unchanged = Some(Unchanged::default());
    clear_unverified(&mut unchanged, &profiles, &Tracked::default());
    assert_eq!(unchanged.chain.priors[0].fate, Fate::Unverified);

    let mut exited = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        entries.clone(),
    );
    exited.exit = Some(Exit {
        verdict: "Warning".into(),
        line: "w".into(),
        not_run: None,
        listed: None,
    });
    clear_unverified(&mut exited, &profiles, &Tracked::default());
    assert_eq!(exited.chain.priors[0].fate, Fate::Unverified);

    let mut subdir = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        entries.clone(),
    );
    subdir.context.top = "/repo".into();
    clear_unverified(&mut subdir, &profiles, &Tracked::default());
    assert_eq!(subdir.chain.priors[0].fate, Fate::Unverified);

    let mut incomplete = run_with(
        vec![prior(AGENTS, "Low", "intent", Fate::Unverified)],
        entries,
    );
    incomplete.not_run.push("lens errors failed".into());
    clear_unverified(&mut incomplete, &profiles, &Tracked::default());
    assert_eq!(incomplete.chain.priors[0].fate, Fate::Unverified);
}
