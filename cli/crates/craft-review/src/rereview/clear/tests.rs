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
        downgraded_from: None,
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
fn depth_routing_protects_unmarked_verifiable_priors_on_light_and_retires_on_full_rescan() {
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

    // A plain Low without `routedSkip` (e.g. from a pre-verify stop or a harm-capped Medium)
    // retires cleanly on both light and full rescans (never wedged).
    let plain_low = unmarked_prior(AGENTS, "Low", "intent", Fate::Unverified);

    // 1. Light rescan protects unmarked full-depth verifiable Lows while clearing plain Low.
    let mut light_run = run_with(
        vec![
            saf_low.clone(),
            fp_low.clone(),
            metric_low.clone(),
            plain_low.clone(),
        ],
        entries.clone(),
    );
    light_run.light = true;
    clear_unverified(&mut light_run, &profiles, &Tracked::default());
    assert_eq!(light_run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(light_run.chain.priors[1].fate, Fate::Unverified);
    assert_eq!(light_run.chain.priors[2].fate, Fate::Unverified);
    assert_eq!(light_run.chain.priors[3].fate, Fate::Cleared);

    // 2. Clean FULL rescan after a finished round retires even unmarked full-depth verifiable Lows
    // once their originating lens re-reads cleanly without reporting them (never wedged).
    let mut full_run = run_with(
        vec![saf_low, fp_low, metric_low, plain_low],
        entries.clone(),
    );
    clear_unverified(&mut full_run, &profiles, &Tracked::default());
    assert_eq!(full_run.chain.priors[0].fate, Fate::Cleared);
    assert_eq!(full_run.chain.priors[1].fate, Fate::Cleared);
    assert_eq!(full_run.chain.priors[2].fate, Fate::Cleared);
    assert_eq!(full_run.chain.priors[3].fate, Fate::Cleared);

    // 3. Medium and promised weak-assertion Low are NEVER cleared even if stamped `routedSkip`.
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
fn unfloored_path_floored_rows_are_protected_from_clear_and_lifted_by_take_unjudged() {
    let profiles = Profile::all().unwrap();
    let entries = vec![entry("rust", "reconciler", &["src/lib.rs"], true)];
    let mut path_floored_low = unmarked_prior("src/lib.rs", "Low", "reconciler", Fate::Unverified);
    path_floored_low
        .row
        .kept
        .insert("deletionOrRecoveryPath".into(), json!(true));
    path_floored_low
        .row
        .kept
        .insert("harmLevel".into(), json!("operator-recovery"));
    let mut path_floored_info =
        unmarked_prior("src/lib.rs", "Info", "reconciler", Fate::Unverified);
    path_floored_info
        .row
        .kept
        .insert("deletionOrRecoveryPath".into(), json!(true));
    path_floored_info
        .row
        .kept
        .insert("harmLevel".into(), json!("outage"));
    for light in [true, false] {
        let mut run = run_with(
            vec![path_floored_low.clone(), path_floored_info.clone()],
            entries.clone(),
        );
        run.light = light;
        clear_unverified(&mut run, &profiles, &Tracked::default());
        assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
        assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
    }
    let mut chain = run_with(vec![path_floored_low], entries).chain;
    let (taken, _) = crate::rereview::take_unjudged(&mut chain, true);
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0]["severity"], json!("Medium"));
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
    let mut metric_skipped = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    metric_skipped
        .row
        .kept
        .insert("metrics".into(), json!({"loc": 200}));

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
    // unmarked nor stamped `routedSkip`), on either light or full rescans, while plain Low retires
    // whether stamped `routedSkip` or left unmarked.
    let mut saf_unmarked = unmarked_prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    saf_unmarked.row.rule_id = "SAF-001".into();
    let plain_skipped = prior(AGENTS, "Low", "intent", Fate::Unverified);
    let plain_unmarked = unmarked_prior(AGENTS, "Low", "intent", Fate::Unverified);
    for light in [true, false] {
        let mut after_inc = run_with(
            vec![
                saf_unmarked.clone(),
                saf_skipped.clone(),
                plain_skipped.clone(),
                plain_unmarked.clone(),
            ],
            entries.clone(),
        );
        after_inc.light = light;
        after_inc.chain.prior.as_mut().unwrap().incomplete = true;
        clear_unverified(&mut after_inc, &profiles, &Tracked::default());
        assert_eq!(after_inc.chain.priors[0].fate, Fate::Unverified);
        assert_eq!(after_inc.chain.priors[1].fate, Fate::Unverified);
        assert_eq!(after_inc.chain.priors[2].fate, Fate::Cleared);
        assert_eq!(after_inc.chain.priors[3].fate, Fate::Cleared);
    }
}

#[test]
fn take_unjudged_and_absorb_tracked_maintain_routed_skip() {
    let profiles = Profile::all().unwrap();
    let entries = vec![entry("rust", "errors", &["src/lib.rs"], true)];

    // 1. `take_unjudged` strips `routedSkip` from both handed finding and `row.kept`.
    let mut saf_skipped = prior("src/lib.rs", "Low", "errors", Fate::Unverified);
    saf_skipped.row.rule_id = "SAF-001".into();
    let mut chain = run_with(vec![saf_skipped.clone()], entries.clone()).chain;
    let (taken, _) = crate::rereview::take_unjudged(&mut chain, false);
    assert_eq!(taken.len(), 1);
    assert!(taken[0].get(crate::verify::ROUTED_SKIP).is_none());
    assert!(
        !chain.priors[0]
            .row
            .kept
            .contains_key(crate::verify::ROUTED_SKIP)
    );

    // 2. `absorb_tracked` strips `routedSkip` when tracking a non-skipped unverified finding (so a
    // subsequent light rescan cannot drop it), while preserving `routedSkip` when skipped.
    let mut run_failed = run_with(vec![saf_skipped.clone()], entries.clone());
    run_failed.light = true;
    let mut failed_finding = vec![json!({
        "file": "src/lib.rs", "line": 6, "ruleId": "SAF-001", "title": "stale doc",
        "severity": "Low", "tier": "unverified", "source": "errors"
    })];
    drop(absorb_tracked(&mut run_failed.chain, &mut failed_finding));
    assert!(
        !run_failed.chain.priors[0]
            .row
            .kept
            .contains_key(crate::verify::ROUTED_SKIP)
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
    let mut run_med = run_with(vec![med.clone()], entries.clone());
    let mut high_over_med = vec![json!({
        "file": "src/lib.rs", "line": 80, "ruleId": "ERR-003", "title": "high bug",
        "severity": "High", "tier": "unverified", "source": "errors"
    })];
    drop(absorb_tracked(&mut run_med.chain, &mut high_over_med));
    assert!(high_over_med[0].get("ledgerDupOfUnverifiedPrior").is_none());

    // 4. Equal-severity must-fix harm escalation (`Medium` without `harmLevel` vs `Medium` with
    // `harmLevel: "outage"`) does NOT collapse onto the non-must-fix prior.
    let mut run_harm = run_with(vec![med], entries);
    let mut outage_med = vec![json!({
        "file": "src/lib.rs", "line": 80, "ruleId": "ERR-003", "title": "medium outage",
        "severity": "Medium", "tier": "unverified", "source": "errors", "harmLevel": "outage"
    })];
    drop(absorb_tracked(&mut run_harm.chain, &mut outage_med));
    assert!(outage_med[0].get("ledgerDupOfUnverifiedPrior").is_none());
}

#[test]
fn tracker_never_collapses_unheld_or_exempt_finding_onto_held_test_gap_prior() {
    let entries = vec![entry("rust", "tests", &["src/lib.rs"], true)];

    let mut weak_outage = unmarked_prior("src/lib.rs", "Medium", "tests", Fate::Unverified);
    weak_outage.row.rule_id = "TST-001".into();
    weak_outage
        .row
        .kept
        .insert("testGap".into(), json!("weak-assertion"));
    weak_outage.row.kept.insert("regression".into(), json!("r"));
    weak_outage
        .row
        .kept
        .insert("harmLevel".into(), json!("outage"));
    let mut run_a = run_with(vec![weak_outage.clone()], entries.clone());
    let mut missing_outage = vec![json!({
        "file": "src/lib.rs", "line": 6, "ruleId": "TST-001", "title": "missing test",
        "severity": "Medium", "tier": "unverified", "source": "tests",
        "testGap": "missing", "harmLevel": "outage"
    })];
    drop(absorb_tracked(&mut run_a.chain, &mut missing_outage));
    assert!(
        missing_outage[0]
            .get("ledgerDupOfUnverifiedPrior")
            .is_none()
    );

    let mut missing_intent = unmarked_prior("src/lib.rs", "Medium", "tests", Fate::Unverified);
    missing_intent.row.rule_id = "INT-001".into();
    missing_intent
        .row
        .kept
        .insert("testGap".into(), json!("missing"));
    missing_intent
        .row
        .kept
        .insert("harmLevel".into(), json!("intent-unmet"));
    let mut run_b = run_with(vec![missing_intent], entries.clone());
    let mut non_test_intent = vec![json!({
        "file": "src/lib.rs", "line": 6, "ruleId": "INT-001", "title": "broken contract",
        "severity": "Medium", "tier": "unverified", "source": "intent",
        "harmLevel": "intent-unmet"
    })];
    drop(absorb_tracked(&mut run_b.chain, &mut non_test_intent));
    assert!(
        non_test_intent[0]
            .get("ledgerDupOfUnverifiedPrior")
            .is_none()
    );

    let mut weak_intent = weak_outage.clone();
    weak_intent
        .row
        .kept
        .insert("harmLevel".into(), json!("intent-unmet"));
    let mut run_c = run_with(vec![weak_intent], entries.clone());
    let mut missing_intent_f = vec![json!({
        "file": "src/lib.rs", "line": 6, "ruleId": "TST-001", "title": "missing intent",
        "severity": "Medium", "tier": "unverified", "source": "tests",
        "testGap": "missing", "harmLevel": "intent-unmet"
    })];
    drop(absorb_tracked(&mut run_c.chain, &mut missing_intent_f));
    assert!(
        missing_intent_f[0]
            .get("ledgerDupOfUnverifiedPrior")
            .is_none()
    );

    let mut run_d = run_with(vec![weak_outage], entries);
    let mut weak_security = vec![json!({
        "file": "src/lib.rs", "line": 6, "ruleId": "TST-001", "title": "weak security test",
        "severity": "Medium", "tier": "unverified", "source": "tests",
        "testGap": "weak-assertion", "regression": "r", "harmLevel": "security"
    })];
    drop(absorb_tracked(&mut run_d.chain, &mut weak_security));
    assert!(weak_security[0].get("ledgerDupOfUnverifiedPrior").is_none());
}

#[test]
fn route_covers_rejects_unnamed_weak_strict_maint_intent_and_panel_downgrades() {
    use crate::rereview::absorb::route_covers;

    // 1. Unnamed weak-assertion host (`harm::cap` caps to Low) must not cover unheld must-fix Low.
    let unnamed_sec = json!({"severity": "Low", "source": "tests", "ruleId": "SAF-004",
        "testGap": "weak-assertion", "harmLevel": "security"});
    let real_sec = json!({"severity": "Low", "source": "security", "ruleId": "SAF-004",
        "harmLevel": "security"});
    assert!(!route_covers(&unnamed_sec, &real_sec));

    // 2. Cross-strict `harm::cap` AND strict-mode maintainability blocking (`Medium` blocks in strict).
    let strict_maint =
        json!({"severity": "Medium", "source": "maintainability", "harmLevel": "none"});
    let maint_op = json!({"severity": "Medium", "source": "maintainability", "harmLevel": "operator-recovery"});
    let non_strict_med =
        json!({"severity": "Medium", "source": "correctness", "harmLevel": "operator-recovery"});
    let non_maint_none =
        json!({"severity": "Medium", "source": "correctness", "harmLevel": "none"});
    assert!(!route_covers(&strict_maint, &non_strict_med));
    assert!(!route_covers(&non_maint_none, &strict_maint));
    assert!(!route_covers(&non_strict_med, &strict_maint));
    assert!(!route_covers(&non_strict_med, &maint_op));

    // 3. Blockable `intent-unmet` must not cover unblockable `outage`.
    let intent_med = json!({"severity": "Medium", "source": "errors", "harmLevel": "intent-unmet"});
    let outage_med = json!({"severity": "Medium", "source": "errors", "harmLevel": "outage"});
    assert!(!route_covers(&intent_med, &outage_med));

    // 4. `tests` weak-assertion host must not cover non-test Medium with equal harm/severity.
    let weak_op = json!({"severity": "Medium", "source": "tests", "testGap": "weak-assertion",
        "regression": "r", "harmLevel": "operator-recovery"});
    assert!(!route_covers(&weak_op, &non_strict_med));

    // 5. Verification panel strength and symmetric metric verifier matching: Batch must not cover
    // Individual, and metric vs non-metric findings never cover each other in either direction.
    let batch_low =
        json!({"severity": "Low", "source": "errors", "ruleId": "ERR-003", "harmLevel": "outage"});
    let indiv_low =
        json!({"severity": "Low", "source": "errors", "ruleId": "SAF-001", "harmLevel": "outage"});
    assert!(!route_covers(&batch_low, &indiv_low));
    let metric_high = json!({"severity": "High", "source": "complexity", "metrics": {"loc": 500}});
    let panel_high = json!({"severity": "High", "source": "errors"});
    let metric_med = json!({"severity": "Medium", "source": "complexity", "metrics": {"loc": 200}});
    let metric_low = json!({"severity": "Low", "source": "complexity", "metrics": {"loc": 100}});
    let saf_low = json!({"severity": "Low", "source": "errors", "ruleId": "SAF-001"});
    assert!(!route_covers(&metric_high, &panel_high));
    assert!(!route_covers(&panel_high, &metric_high));
    assert!(!route_covers(&metric_med, &non_strict_med));
    assert!(!route_covers(&metric_low, &saf_low));
    assert!(!route_covers(&saf_low, &metric_low));
    assert!(route_covers(&metric_high, &metric_high));
}

#[test]
fn route_covers_enforces_tool_verifier_and_regression_reachability_parity() {
    use crate::rereview::absorb::route_covers;

    let tool_high = json!({"severity": "High", "source": "clippy", "toolRule": "clippy::unwrap_used",
        "ruleId": "SAF-001", "harmLevel": "outage"});
    let merged_tool_lens = json!({"severity": "High", "source": "errors",
        "sources": ["errors", "clippy"], "ruleId": "SAF-001", "harmLevel": "outage"});
    let lens_high =
        json!({"severity": "High", "source": "errors", "ruleId": "SAF-001", "harmLevel": "outage"});
    assert!(!route_covers(&lens_high, &tool_high));
    assert!(!route_covers(&tool_high, &lens_high));
    assert!(!route_covers(&merged_tool_lens, &tool_high));
    assert!(!route_covers(&tool_high, &merged_tool_lens));
    assert!(route_covers(&tool_high, &tool_high));
    assert!(route_covers(&merged_tool_lens, &merged_tool_lens));
    let missing_no_reg = json!({"severity": "Medium", "source": "tests", "testGap": "missing",
        "harmLevel": "operator-recovery"});
    let missing_with_reg = json!({"severity": "Medium", "source": "tests", "testGap": "missing",
        "regression": "drops record", "harmLevel": "operator-recovery"});
    assert!(!route_covers(&missing_no_reg, &missing_with_reg));
    assert!(route_covers(&missing_with_reg, &missing_no_reg));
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

fn tool_prior(file: &str, line: i64, tool: &str, rule: &str, title: &str) -> PriorFinding {
    PriorFinding {
        row: LedgerRow {
            file: file.into(),
            line,
            severity: "Low".into(),
            tier: "unverified".into(),
            disposition: "open".into(),
            source: tool.into(),
            tool_rule: rule.into(),
            title: title.into(),
            why: "tool diagnostic".into(),
            ..LedgerRow::default()
        },
        fate: Fate::Unverified,
        located: false,
        contradicts: None,
        downgraded_from: None,
    }
}

/// A gate whose tools scanned as `scans` say and no other did.
fn gate_with_scans(profile: &str, scans: Vec<crate::gate::ToolScan>) -> crate::gate::Gate {
    crate::gate::Gate {
        tracks: vec![crate::gate::Track {
            profile: profile.into(),
            status: crate::gate::Status::Pass,
            tool_scans: scans,
            ..crate::gate::Track::default()
        }],
        ..crate::gate::Gate::default()
    }
}

#[test]
fn deterministic_tool_prior_retires_on_fixes_and_rescan_when_clean_and_stays_when_raw_diag_remains()
{
    use crate::gate::{ToolDiag, ToolScan};

    let profiles = Profile::all().unwrap();
    let unwrap = || {
        tool_prior(
            "src/lib.rs",
            42,
            "semgrep",
            "rust.no-unwrap",
            "avoid unwrap",
        )
    };

    // 1. On ReScope::Fixes: fix edits line 100 while line 42 STILL has the warning in raw
    // ToolScan (even though line filtering emitted 0 seeds and even if the message wording
    // changed while the rule matches) -> MUST stay Unverified!
    let mut still_present = run_with(vec![unwrap()], vec![]);
    still_present.context.re_review = ReScope::Fixes;
    still_present.gate = gate_with_scans(
        "rust",
        vec![ToolScan {
            tool: "semgrep".into(),
            files: vec!["src/lib.rs".into()],
            findings: vec![ToolDiag {
                file: "src/lib.rs".into(),
                rule: "rust.no-unwrap".into(),
                title: "reworded diagnostic message".into(),
            }],
        }],
    );
    clear_unverified(&mut still_present, &profiles, &Tracked::default());
    assert_eq!(still_present.chain.priors[0].fate, Fate::Unverified);

    // 2. On ReScope::Fixes AND ReScope::Rescan: fix resolves line 42 and semgrep scans
    // src/lib.rs cleanly (empty findings or only a different rule, even sharing the same title)
    // -> retires to Cleared!
    for scope in [ReScope::Fixes, ReScope::Rescan] {
        let mut resolved = run_with(vec![unwrap()], vec![]);
        resolved.context.re_review = scope;
        resolved.gate = gate_with_scans(
            "rust",
            vec![ToolScan {
                tool: "semgrep".into(),
                files: vec!["src/lib.rs".into()],
                findings: vec![ToolDiag {
                    file: "src/lib.rs".into(),
                    rule: "rust.no-expect".into(),
                    title: "avoid unwrap".into(),
                }],
            }],
        );
        clear_unverified(&mut resolved, &profiles, &Tracked::default());
        assert_eq!(resolved.chain.priors[0].fate, Fate::Cleared, "{scope:?}");
        // restore_cleared restores tool-cleared priors back to Unverified.
        restore_cleared(&mut resolved.chain);
        assert_eq!(resolved.chain.priors[0].fate, Fate::Unverified, "{scope:?}");
    }

    // 3. When semgrep failed or timed out (no ToolScan of its own, only another tool's, even though
    // track.status == Pass) -> stays Unverified!
    let mut no_own_scan = run_with(vec![unwrap()], vec![]);
    no_own_scan.context.re_review = ReScope::Fixes;
    no_own_scan.gate = gate_with_scans(
        "rust",
        vec![ToolScan {
            tool: "statix".into(),
            files: vec!["src/lib.rs".into()],
            findings: vec![],
        }],
    );
    clear_unverified(&mut no_own_scan, &profiles, &Tracked::default());
    assert_eq!(no_own_scan.chain.priors[0].fate, Fate::Unverified);
}

#[test]
fn mixed_tool_and_llm_prior_is_never_retired_by_clean_tool_scan() {
    use crate::gate::ToolScan;

    let profiles = Profile::all().unwrap();
    let mut mixed = tool_prior("src/lib.rs", 10, "semgrep", "rust.no-unwrap", "used unwrap");
    mixed.row.sources = Some(vec![Value::from("semgrep"), Value::from("errors")]);

    for scope in [ReScope::Fixes, ReScope::Rescan] {
        let mut run = run_with(vec![mixed.clone()], vec![]);
        run.context.re_review = scope;
        run.gate = gate_with_scans(
            "rust",
            vec![ToolScan {
                tool: "semgrep".into(),
                files: vec!["src/lib.rs".into()],
                findings: vec![],
            }],
        );
        clear_unverified(&mut run, &profiles, &Tracked::default());
        assert_eq!(run.chain.priors[0].fate, Fate::Unverified, "{scope:?}");
    }
}

#[test]
fn semgrep_statix_and_deadnix_retire_on_clean_scans_and_keep_unscanned_or_matching_priors() {
    use crate::gate::{ToolDiag, ToolScan};

    let profiles = Profile::all().unwrap();
    let mut run = run_with(
        vec![
            tool_prior("src/lib.rs", 5, "semgrep", "rust.no-unwrap", "avoid unwrap"),
            tool_prior(
                "src/other.rs",
                5,
                "semgrep",
                "rust.no-unwrap",
                "avoid unwrap",
            ),
            tool_prior("a.nix", 2, "statix", "W03", "use inherit"),
            tool_prior("a.nix", 1, "deadnix", "", "Unused lambda pattern: self"),
            tool_prior("a.nix", 3, "deadnix", "", "Unused let binding: kept"),
        ],
        vec![],
    );
    run.context.re_review = ReScope::Fixes;
    run.gate = crate::gate::Gate {
        tracks: vec![
            crate::gate::Track {
                profile: "rust".into(),
                status: crate::gate::Status::Pass,
                tool_scans: vec![ToolScan {
                    tool: "semgrep".into(),
                    // src/other.rs was NOT scanned -> must stay Unverified.
                    files: vec!["src/lib.rs".into()],
                    findings: vec![],
                }],
                ..crate::gate::Track::default()
            },
            crate::gate::Track {
                profile: "nix".into(),
                status: crate::gate::Status::Pass,
                tool_scans: vec![
                    ToolScan {
                        tool: "statix".into(),
                        files: vec!["a.nix".into()],
                        findings: vec![],
                    },
                    ToolScan {
                        tool: "deadnix".into(),
                        files: vec!["a.nix".into()],
                        // Only the second deadnix binding still exists (matched by title).
                        findings: vec![ToolDiag {
                            file: "a.nix".into(),
                            rule: String::new(),
                            title: "unused let binding: kept".into(),
                        }],
                    },
                ],
                ..crate::gate::Track::default()
            },
        ],
        ..crate::gate::Gate::default()
    };

    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(
        run.chain.priors[0].fate,
        Fate::Cleared,
        "semgrep scanned clean"
    );
    assert_eq!(
        run.chain.priors[1].fate,
        Fate::Unverified,
        "semgrep unscanned file"
    );
    assert_eq!(
        run.chain.priors[2].fate,
        Fate::Cleared,
        "statix scanned clean"
    );
    assert_eq!(
        run.chain.priors[3].fate,
        Fate::Cleared,
        "deadnix resolved binding"
    );
    assert_eq!(
        run.chain.priors[4].fate,
        Fate::Unverified,
        "deadnix binding still present"
    );
}

#[test]
fn deterministic_tool_clearing_respects_all_guards_and_tracked_findings() {
    use crate::gate::ToolScan;

    let profiles = Profile::all().unwrap();
    let clean_scan = || {
        gate_with_scans(
            "rust",
            vec![ToolScan {
                tool: "semgrep".into(),
                files: vec!["src/lib.rs".into()],
                findings: vec![],
            }],
        )
    };
    let semgrep_p = || tool_prior("src/lib.rs", 10, "semgrep", "rust.a", "msg");

    // ReScope::First -> untouched.
    let mut first = run_with(vec![semgrep_p()], vec![]);
    first.context.re_review = ReScope::First;
    first.gate = clean_scan();
    clear_unverified(&mut first, &profiles, &Tracked::default());
    assert_eq!(first.chain.priors[0].fate, Fate::Unverified);

    // Judged, carried or already settled, so not unverified -> untouched.
    for fate in [
        Fate::Pending,
        Fate::StillOpen,
        Fate::Regressed,
        Fate::Resolved,
        Fate::Carried,
        Fate::Deferred,
        Fate::Covered,
        Fate::Reverify,
    ] {
        let mut settled = semgrep_p();
        settled.fate = fate;
        let mut run = run_with(vec![settled], vec![]);
        run.context.re_review = ReScope::Fixes;
        run.gate = clean_scan();
        clear_unverified(&mut run, &profiles, &Tracked::default());
        assert_eq!(run.chain.priors[0].fate, fate);
    }

    // Author set aside -> untouched.
    let mut aside = semgrep_p();
    aside.row.disposition = "rejected".into();
    let mut run_aside = run_with(vec![aside], vec![]);
    run_aside.context.re_review = ReScope::Fixes;
    run_aside.gate = clean_scan();
    clear_unverified(&mut run_aside, &profiles, &Tracked::default());
    assert_eq!(run_aside.chain.priors[0].fate, Fate::Unverified);

    // Tracked finding still present -> untouched.
    let mut run_tracked = run_with(vec![semgrep_p()], vec![]);
    run_tracked.context.re_review = ReScope::Fixes;
    run_tracked.gate = clean_scan();
    let mut current = vec![json!({
        "file": "src/lib.rs", "line": 10, "severity": "Low",
        "source": "semgrep", "toolRule": "rust.a", "title": "msg", "why": "still here"
    })];
    let (_, tracked) = absorb_tracked(&mut run_tracked.chain, &mut current);
    clear_unverified(&mut run_tracked, &profiles, &tracked);
    assert_eq!(run_tracked.chain.priors[0].fate, Fate::Unverified);

    // Non-deterministic tool (semver) -> untouched.
    let mut run_semver = run_with(
        vec![tool_prior("src/lib.rs", 10, "semver", "break", "breaking")],
        vec![],
    );
    run_semver.context.re_review = ReScope::Fixes;
    run_semver.gate = gate_with_scans(
        "rust",
        vec![ToolScan {
            tool: "semver".into(),
            files: vec!["src/lib.rs".into()],
            findings: vec![],
        }],
    );
    clear_unverified(&mut run_semver, &profiles, &Tracked::default());
    assert_eq!(run_semver.chain.priors[0].fate, Fate::Unverified);

    // Empty rule AND empty title -> fail-closed (untouched).
    let mut run_empty = run_with(
        vec![tool_prior("src/lib.rs", 10, "semgrep", "", "")],
        vec![],
    );
    run_empty.context.re_review = ReScope::Fixes;
    run_empty.gate = clean_scan();
    clear_unverified(&mut run_empty, &profiles, &Tracked::default());
    assert_eq!(run_empty.chain.priors[0].fate, Fate::Unverified);
}

#[test]
fn diag_matches_prior_mixed_rule_fallback_fails_closed_on_empty_titles() {
    use crate::gate::ToolScan;

    let profiles = Profile::all().unwrap();

    // Mixed ruled prior vs rule-less diag: matches by normalized title, failing closed when
    // either prior title or diag title is empty.
    let mut run_mixed_diag = run_with(
        vec![
            tool_prior("src/lib.rs", 10, "semgrep", "rust.a", "same warning"),
            tool_prior("src/lib.rs", 11, "semgrep", "rust.b", "other warning"),
            tool_prior("src/lib.rs", 12, "semgrep", "rust.c", ""),
        ],
        vec![],
    );
    run_mixed_diag.context.re_review = ReScope::Fixes;
    run_mixed_diag.gate = gate_with_scans(
        "rust",
        vec![ToolScan {
            tool: "semgrep".into(),
            files: vec!["src/lib.rs".into()],
            findings: vec![crate::gate::ToolDiag {
                file: "src/lib.rs".into(),
                rule: String::new(),
                title: "same warning".into(),
            }],
        }],
    );
    clear_unverified(&mut run_mixed_diag, &profiles, &Tracked::default());
    assert_eq!(run_mixed_diag.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run_mixed_diag.chain.priors[1].fate, Fate::Cleared);
    assert_eq!(run_mixed_diag.chain.priors[2].fate, Fate::Unverified);

    // Empty `diag.title` in mixed-rule fallback fails closed even when `prior_title` is non-empty.
    let mut run_empty_diag_title = run_with(
        vec![tool_prior(
            "src/lib.rs",
            10,
            "semgrep",
            "rust.b",
            "other warning",
        )],
        vec![],
    );
    run_empty_diag_title.context.re_review = ReScope::Fixes;
    run_empty_diag_title.gate = gate_with_scans(
        "rust",
        vec![ToolScan {
            tool: "semgrep".into(),
            files: vec!["src/lib.rs".into()],
            findings: vec![crate::gate::ToolDiag {
                file: "src/lib.rs".into(),
                rule: String::new(),
                title: String::new(),
            }],
        }],
    );
    clear_unverified(&mut run_empty_diag_title, &profiles, &Tracked::default());
    assert_eq!(run_empty_diag_title.chain.priors[0].fate, Fate::Unverified);

    // Rule-less prior vs ruled diag (alone, not masked by a rule-less diag): matches by title.
    let mut run_ruleless_prior = run_with(
        vec![
            tool_prior("src/lib.rs", 13, "semgrep", "", "same warning"),
            tool_prior("src/lib.rs", 14, "semgrep", "", "different warning"),
        ],
        vec![],
    );
    run_ruleless_prior.context.re_review = ReScope::Fixes;
    run_ruleless_prior.gate = gate_with_scans(
        "rust",
        vec![ToolScan {
            tool: "semgrep".into(),
            files: vec!["src/lib.rs".into()],
            findings: vec![crate::gate::ToolDiag {
                file: "src/lib.rs".into(),
                rule: "some_rule".into(),
                title: "same warning".into(),
            }],
        }],
    );
    clear_unverified(&mut run_ruleless_prior, &profiles, &Tracked::default());
    assert_eq!(run_ruleless_prior.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run_ruleless_prior.chain.priors[1].fate, Fate::Cleared);
}

#[test]
fn diag_matches_prior_ruleless_fails_closed_on_empty_diag_title() {
    use crate::gate::{ToolDiag, ToolScan};

    let profiles = Profile::all().unwrap();
    let mut run = run_with(
        vec![tool_prior(
            "a.nix",
            1,
            "deadnix",
            "",
            "Unused lambda pattern: pkgs",
        )],
        vec![],
    );
    run.context.re_review = ReScope::Fixes;
    run.gate = gate_with_scans(
        "nix",
        vec![ToolScan {
            tool: "deadnix".into(),
            files: vec!["a.nix".into()],
            findings: vec![ToolDiag {
                file: "a.nix".into(),
                rule: String::new(),
                title: String::new(),
            }],
        }],
    );
    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
}

#[test]
fn merged_multi_tool_priors_fail_closed() {
    use crate::gate::ToolScan;

    let profiles = Profile::all().unwrap();

    // Merged multi-tool priors (`statix`+`deadnix`, `semgrep`+`clippy`, including non-adjacent
    // repeats) MUST stay Unverified even when every tool scanned cleanly,
    // because dedup::merge only kept the winning tool's `(toolRule, title)`.
    let mut statix_deadnix = tool_prior("a.nix", 1, "statix", "W03", "use inherit");
    statix_deadnix.row.sources = Some(vec![Value::from("statix"), Value::from("deadnix")]);

    let mut semgrep_clippy =
        tool_prior("src/lib.rs", 5, "semgrep", "rust.no-unwrap", "avoid unwrap");
    semgrep_clippy.row.sources = Some(vec![Value::from("semgrep"), Value::from("clippy")]);

    let mut repeated = tool_prior("a.nix", 5, "statix", "W04", "use inherit from");
    repeated.row.sources = Some(vec![
        Value::from("statix"),
        Value::from("deadnix"),
        Value::from("statix"),
    ]);

    // Unmerged single-tool prior (`sources: None`, no merge marker) still retires cleanly.
    let unmerged_single = tool_prior(
        "src/lib.rs",
        9,
        "semgrep",
        "rust.no-return",
        "unneeded return",
    );

    let mut run = run_with(
        vec![statix_deadnix, semgrep_clippy, repeated, unmerged_single],
        vec![],
    );
    run.context.re_review = ReScope::Fixes;
    run.gate = crate::gate::Gate {
        tracks: vec![
            crate::gate::Track {
                profile: "nix".into(),
                status: crate::gate::Status::Pass,
                tool_scans: vec![
                    ToolScan {
                        tool: "statix".into(),
                        files: vec!["a.nix".into()],
                        findings: vec![],
                    },
                    ToolScan {
                        tool: "deadnix".into(),
                        files: vec!["a.nix".into()],
                        findings: vec![],
                    },
                ],
                ..crate::gate::Track::default()
            },
            crate::gate::Track {
                profile: "rust".into(),
                status: crate::gate::Status::Pass,
                tool_scans: vec![ToolScan {
                    tool: "semgrep".into(),
                    files: vec!["src/lib.rs".into()],
                    findings: vec![],
                }],
                ..crate::gate::Track::default()
            },
        ],
        ..crate::gate::Gate::default()
    };

    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[2].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[3].fate, Fate::Cleared);
}

#[test]
fn merged_same_tool_deadnix_prior_fails_closed() {
    use crate::gate::{ToolDiag, ToolScan};

    let profiles = Profile::all().unwrap();

    // Real same-tool `dedup::merge` of two `deadnix` seeds on the same line: keeps only the first
    // member's title while setting `sources: ["deadnix"]` and `MERGED_BY` in `why`. Even when the
    // winning binding (`pkgs`) is fixed and `deadnix` only reports the merged-away binding (`self`)
    // it MUST stay Unverified.
    let (merged_pool, folded) = crate::dedup::merge(
        &[
            json!({
                "file": "a.nix", "line": 1, "severity": "Low", "source": "deadnix",
                "title": "Unused lambda pattern: pkgs",
                "why": "deadnix reports it on a line this change added."
            }),
            json!({
                "file": "a.nix", "line": 1, "severity": "Low", "source": "deadnix",
                "title": "Unused lambda pattern: self",
                "why": "deadnix reports it on a line this change added."
            }),
        ],
        None,
    );
    assert_eq!(folded, 1);
    assert_eq!(merged_pool.len(), 1);
    let mut merged_row = LedgerRow::open(&merged_pool[0]);
    merged_row.tier = "unverified".into();
    let merged_deadnix = PriorFinding {
        row: merged_row,
        fate: Fate::Unverified,
        located: false,
        contradicts: None,
        downgraded_from: None,
    };

    // Merged marker via `sources: Some([tool])` alone (even with empty `source` and plain `why`).
    let mut sources_only_merged = tool_prior("a.nix", 2, "", "", "Unused lambda pattern: other");
    sources_only_merged.row.sources = Some(vec![Value::from("deadnix")]);

    // Merged marker via `MERGED_BY` in `why` alone (even with `sources: None`).
    let mut why_only_merged = tool_prior("a.nix", 3, "deadnix", "", "Unused lambda pattern: pkgs");
    why_only_merged.row.why = format!("deadnix reports it{}deadnix)", crate::dedup::MERGED_BY);

    // Unmerged single-tool `deadnix` prior still retires cleanly when absent from the scan.
    let unmerged_deadnix = tool_prior("a.nix", 4, "deadnix", "", "Unused lambda pattern: gone");

    let mut run = run_with(
        vec![
            merged_deadnix,
            sources_only_merged,
            why_only_merged,
            unmerged_deadnix,
        ],
        vec![],
    );
    run.context.re_review = ReScope::Fixes;
    run.gate = gate_with_scans(
        "nix",
        vec![ToolScan {
            tool: "deadnix".into(),
            files: vec!["a.nix".into()],
            findings: vec![ToolDiag {
                file: "a.nix".into(),
                rule: String::new(),
                title: "unused lambda pattern: self".into(),
            }],
        }],
    );

    clear_unverified(&mut run, &profiles, &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[1].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[2].fate, Fate::Unverified);
    assert_eq!(run.chain.priors[3].fate, Fate::Cleared);
}

/// A gate tool's fresh unverified seed on `a.nix`, under the rule id statix and deadnix share.
fn nix_seed(line: i64, tool: &str, rule: &str, title: &str) -> Value {
    let mut f = json!({
        "file": "a.nix", "line": line, "severity": "Low", "tier": "unverified", "source": tool,
        "ruleId": "MNT-001", "title": title, "why": "seeded by the gate"
    });
    if !rule.is_empty() {
        f["toolRule"] = json!(rule);
    }
    f
}

/// The round after `run`'s: its ledger with `settled`, saved as JSON and read back as the priors.
fn next_round(run: &RunState, settled: &[Value]) -> RunState {
    let saved = serde_json::to_string(&ledger(&run.chain, settled)).unwrap();
    let rows: Vec<LedgerRow> = serde_json::from_str(&saved).unwrap();
    let priors = rows
        .into_iter()
        .map(|row| PriorFinding {
            row,
            fate: Fate::Unverified,
            located: false,
            contradicts: None,
            downgraded_from: None,
        })
        .collect();
    let mut next = run_with(priors, vec![]);
    next.context.re_review = ReScope::Fixes;
    next
}

/// Clean scans of `a.nix` by both Nix linters, each of `live` still reported by its tool.
fn nix_gate(live: &[&Value]) -> crate::gate::Gate {
    let scan = |tool: &str| crate::gate::ToolScan {
        tool: tool.into(),
        files: vec!["a.nix".into()],
        findings: live
            .iter()
            .filter(|f| f["source"] == tool)
            .map(|f| crate::gate::ToolDiag {
                file: "a.nix".into(),
                rule: crate::tool::rule_key(f),
                title: crate::tool::title_key(f),
            })
            .collect(),
    };
    gate_with_scans("nix", vec![scan("statix"), scan("deadnix")])
}

/// Round 1 leaves `host` unverified, a round per `fresh` absorbs it into the host's row, and the
/// last one finds only `live` still reported: the row's fate there.
fn fate_after_absorbing(host: &Value, fresh: &[&Value], live: &[&Value]) -> Fate {
    let first = run_with(vec![], vec![]);
    let mut run = next_round(&first, std::slice::from_ref(host));
    for f in fresh {
        let mut settled = vec![(*f).clone()];
        let (_, tracked) = absorb_tracked(&mut run.chain, &mut settled);
        assert!(tracked.holds(f), "absorbed: {f}");
        run = next_round(&run, &settled);
        assert_eq!(run.chain.priors.len(), 1, "one row for all");
    }
    run.gate = nix_gate(live);
    clear_unverified(&mut run, &Profile::all().unwrap(), &Tracked::default());
    run.chain.priors[0].fate
}

/// The row's own diagnostic is gone, but another tool's was absorbed into it, and only a text on
/// the row says so.
#[test]
fn a_row_another_finding_was_absorbed_into_never_retires_with_its_own_diagnostic() {
    let binding = nix_seed(1, "deadnix", "", "Unused lambda pattern: pkgs");
    let lint = nix_seed(20, "statix", "W04", "Assignment instead of inherit from");
    for (host, fresh) in [(&binding, &lint), (&lint, &binding)] {
        assert_eq!(
            fate_after_absorbing(host, &[fresh], &[fresh]),
            Fate::Unverified,
            "{host}"
        );
    }

    // Nothing absorbed: the same row retires once its diagnostic is gone.
    for own in [&binding, &lint] {
        assert_eq!(fate_after_absorbing(own, &[], &[]), Fate::Cleared, "{own}");
    }
}

/// The tool reporting the row's own diagnostic again, wherever an edit above moved it, adds nothing
/// the scan does not judge; one report of another finding, before it or after, does.
#[test]
fn a_row_only_its_own_diagnostic_was_absorbed_into_retires_with_it() {
    let binding = nix_seed(1, "deadnix", "", "Unused lambda pattern: pkgs");
    let lint = nix_seed(20, "statix", "W04", "Assignment instead of inherit from");
    for (own, other) in [(&binding, &lint), (&lint, &binding)] {
        let mut moved = own.clone();
        moved["line"] = json!(7);
        for (fresh, live, fate) in [
            (vec![own], vec![], Fate::Cleared),
            (vec![&moved, own, &moved], vec![], Fate::Cleared),
            (vec![&moved], vec![&moved], Fate::Unverified),
            (vec![&moved, other], vec![other], Fate::Unverified),
            (vec![other, &moved], vec![other], Fate::Unverified),
        ] {
            assert_eq!(
                fate_after_absorbing(own, &fresh, &live),
                fate,
                "{own}: {fresh:?}"
            );
        }
        // Named by its title alone, it may be another rule's.
        let mut unnamed = lint.clone();
        unnamed.as_object_mut().unwrap().remove("toolRule");
        assert_eq!(
            fate_after_absorbing(&lint, &[&unnamed], &[]),
            Fate::Unverified
        );
    }
}

/// Another tool's report under the row's rule is not the row's own, nor is a lens's finding a
/// tool's; the mark goes once anything else is absorbed.
#[test]
fn only_a_tools_own_repeat_is_marked_as_one() {
    use super::super::clear::OWN_REPEATS;
    let seed = |tool: &str| {
        let mut f = nix_seed(1, tool, "a", "msg");
        f["ruleId"] = json!("");
        f
    };
    let marked = |host: &Value, fresh: &[Value]| {
        let mut run = next_round(&run_with(vec![], vec![]), std::slice::from_ref(host));
        for f in fresh {
            let (_, tracked) = absorb_tracked(&mut run.chain, &mut vec![f.clone()]);
            assert!(tracked.holds(f), "absorbed: {f}");
        }
        run.chain.priors[0].row.kept.contains_key(OWN_REPEATS)
    };
    let (own, other) = (seed("semgrep"), seed("statix"));
    assert!(marked(&own, std::slice::from_ref(&own)));
    assert!(!marked(&other, std::slice::from_ref(&own)));
    assert!(!marked(&own, &[own.clone(), other]));
    // One that carries another finding of its own.
    let mut carrying = own.clone();
    carrying["why"] = json!(crate::absorbed::absorb_into(
        "w",
        &nix_seed(20, "semgrep", "r", "other")
    ));
    assert!(!marked(&own, &[carrying]));
    let mut lens = seed("errors");
    lens.as_object_mut().unwrap().remove("toolRule");
    assert!(!marked(&lens, std::slice::from_ref(&lens)));
}

/// The site names one title, so a merge absorbed under the host's own title hides the other.
#[test]
fn a_merge_absorbed_under_the_rows_own_title_keeps_the_row() {
    let pkgs = nix_seed(1, "deadnix", "", "Unused lambda pattern: pkgs");
    let own = nix_seed(1, "deadnix", "", "Unused lambda pattern: self");
    let (merged, folded) = crate::dedup::merge(&[pkgs.clone(), own.clone()], None);
    assert_eq!((folded, &merged[0]["title"]), (1, &pkgs["title"]));
    // After the row's own repeat at the merge's line too, whose site then reads the same.
    for fresh in [vec![&merged[0]], vec![&pkgs, &merged[0]]] {
        assert_eq!(
            fate_after_absorbing(&pkgs, &fresh, &[&own]),
            Fate::Unverified
        );
    }
}

/// The reports past the named sites are only counted, and count as much.
#[test]
fn a_row_that_only_counts_its_absorbed_reports_never_retires() {
    let mut p = tool_prior("a.nix", 1, "deadnix", "", "Unused lambda pattern: pkgs");
    p.row.why = "tool diagnostic — (+2 more report(s) at this site)".into();
    let mut run = run_with(vec![p], vec![]);
    run.context.re_review = ReScope::Fixes;
    run.gate = nix_gate(&[]);
    clear_unverified(&mut run, &Profile::all().unwrap(), &Tracked::default());
    assert_eq!(run.chain.priors[0].fate, Fate::Unverified);
}

/// One run of the tool vouches for the file while another, which does not, still reports the finding
/// there, or a diagnostic it does not name.
#[test]
fn a_diagnostic_of_a_run_that_did_not_vouch_for_the_file_keeps_the_row() {
    let diag = |file: &str, rule: &str, title: &str| crate::gate::ToolDiag {
        file: file.into(),
        rule: rule.into(),
        title: title.into(),
    };
    for (live, fate) in [
        (diag("src/lib.rs", "a", "msg"), Fate::Unverified),
        (diag("src/lib.rs", "", ""), Fate::Unverified),
        (diag("src/lib.rs", "b", "msg"), Fate::Cleared),
        (diag("src/other.rs", "a", "msg"), Fate::Cleared),
    ] {
        let scan = |files: &[&str], findings: Vec<crate::gate::ToolDiag>| crate::gate::ToolScan {
            tool: "semgrep".into(),
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            findings,
        };
        let prior = tool_prior("src/lib.rs", 10, "semgrep", "a", "msg");
        let mut run = run_with(vec![prior], vec![]);
        run.context.re_review = ReScope::Fixes;
        run.gate = gate_with_scans(
            "rust",
            vec![scan(&["src/lib.rs"], vec![]), scan(&[], vec![live.clone()])],
        );
        clear_unverified(&mut run, &Profile::all().unwrap(), &Tracked::default());
        assert_eq!(run.chain.priors[0].fate, fate, "{live:?}");
    }
}

/// An older binary absorbs a site through `absorb_into` alone and leaves the mark as it was: the
/// mark covers the sites it was set over and no more, named or only counted. The known limit: a
/// finding of exactly the file, line and title of a site already named adds no site, so the mark
/// still covers them all and the row retires with its own diagnostic, the other one still live.
#[test]
fn a_mark_left_over_a_site_it_does_not_cover_keeps_the_row() {
    use super::super::clear::OWN_REPEATS;
    let own = nix_seed(1, "deadnix", "", "Unused lambda pattern: pkgs");
    let foreign = nix_seed(20, "statix", "W04", "Assignment instead of inherit from");
    for repeats in [1, 3, 5] {
        let mut run = next_round(&run_with(vec![], vec![]), std::slice::from_ref(&own));
        for line in 0..repeats {
            let mut moved = own.clone();
            moved["line"] = json!(30 + line);
            drop(absorb_tracked(&mut run.chain, &mut vec![moved]));
        }
        let fate = |edit: &dyn Fn(&mut LedgerRow)| {
            let mut next = next_round(&run, &[]);
            edit(&mut next.chain.priors[0].row);
            next.gate = nix_gate(&[&foreign]);
            clear_unverified(&mut next, &Profile::all().unwrap(), &Tracked::default());
            next.chain.priors[0].fate
        };
        assert_eq!(fate(&|_| ()), Fate::Cleared, "{repeats}");
        let absorbed = fate(&|row| row.why = crate::absorbed::absorb_into(&row.why, &foreign));
        assert_eq!(absorbed, Fate::Unverified, "{repeats}");
        // The known limit, as it is: another tool's finding that reads as the first site does.
        let mut alike = foreign.clone();
        alike["line"] = json!(30);
        alike["title"] = own["title"].clone();
        let hidden = fate(&|row| row.why = crate::absorbed::absorb_into(&row.why, &alike));
        assert_eq!(hidden, Fate::Cleared, "{repeats}: the known limit");
        // A mark of any other shape is none.
        let bare = fate(&|row| {
            row.kept.insert(OWN_REPEATS.into(), json!(true));
        });
        assert_eq!(bare, Fate::Unverified, "{repeats}");
    }
}

/// A clean clippy run does not prove it compiled the file, so whatever the gate says of it, the row
/// is carried on.
#[test]
fn a_clippy_row_is_never_retired_by_a_clean_gate_and_stays_carried() {
    let passes = ["clippy", "clippy-pedantic"];
    for scope in [ReScope::Fixes, ReScope::Rescan] {
        let priors = passes
            .map(|t| tool_prior("src/lib.rs", 10, t, "clippy::a", "msg"))
            .to_vec();
        let mut run = run_with(priors, vec![]);
        run.context.re_review = scope;
        let clean = passes.map(|t| crate::gate::ToolScan {
            tool: t.into(),
            files: vec!["src/lib.rs".into()],
            findings: vec![],
        });
        run.gate = gate_with_scans("rust", clean.to_vec());
        clear_unverified(&mut run, &Profile::all().unwrap(), &Tracked::default());
        let fates: Vec<Fate> = run.chain.priors.iter().map(|p| p.fate).collect();
        assert_eq!(fates, [Fate::Unverified; 2], "{scope:?}");
        let rows = ledger(&run.chain, &[]);
        let open: Vec<&str> = rows
            .iter()
            .filter(|r| r.disposition == "open")
            .map(|r| r.source.as_str())
            .collect();
        assert_eq!(open, passes, "{scope:?}");
    }
}
