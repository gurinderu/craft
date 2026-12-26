use serde_json::json;

use super::ledger;
use crate::ledger::LedgerRow;
use crate::rereview::{Chain, Fate, PriorFinding};

fn prior(title: &str, disposition: &str, fate: Fate) -> PriorFinding {
    PriorFinding {
        row: LedgerRow {
            file: "src/lib.rs".into(),
            severity: "High".into(),
            tier: "confirmed".into(),
            disposition: disposition.into(),
            title: title.into(),
            ..LedgerRow::default()
        },
        fate,
        located: false,
        contradicts: None,
        downgraded_from: None,
    }
}

#[test]
fn an_incomplete_round_restores_pending_downgraded_from_severity_and_why() {
    let mut p = prior("downgraded", "open", Fate::StillOpen);
    p.row.severity = "Low".into();
    p.row.why = "core defect — fix incomplete (severity lowered from High to Low): edge".into();
    p.downgraded_from = Some("High".into());
    let chain = Chain {
        priors: vec![p],
        ..Chain::default()
    };
    let rows = ledger(&chain, &[], &[], false);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].severity, "High");
    assert_eq!(
        rows[0].why,
        "core defect — fix incomplete (severity lowering UNVERIFIED: the round ended before its red team settled it): edge"
    );
}

/// A round that did not finish closes nothing: a prior its adjudicator judged resolved stays open
/// for the next round (its red team may never have run) without that adjudicator's note, the
/// author's word stands, the carried tombstones stay, what its verifiers settled is kept, a refuted
/// finding aside, and the open findings of a round a new chain dropped are kept. Each finding once:
/// a prior the memory set aside is left to the memory's row, one sent to the verifiers to this
/// round's finding, and a dropped one this round found again to its settled finding.
#[test]
fn an_incomplete_round_closes_no_prior_and_keeps_what_it_settled() {
    let chain = Chain {
        priors: vec![
            prior("resolved", "open", Fate::Resolved),
            prior("pending", "open", Fate::Pending),
            prior("set aside", "rejected", Fate::Retired),
            prior("absorbed", "open", Fate::SetAside),
            prior("deferral gone", "deferred", Fate::Pending),
            prior("reverified", "open", Fate::Reverify),
            prior("merged by the dedup", "open", Fate::Reverify),
        ],
        dropped: vec![
            LedgerRow {
                title: "dropped".into(),
                disposition: "open".into(),
                ..LedgerRow::default()
            },
            LedgerRow {
                file: "src/a.rs".into(),
                title: "new".into(),
                disposition: "open".into(),
                ..LedgerRow::default()
            },
        ],
        tombstones: vec![LedgerRow {
            title: "old".into(),
            disposition: "closed".into(),
            ..LedgerRow::default()
        }],
        ..Chain::default()
    };
    let settled = [
        json!({"file": "src/a.rs", "title": "new", "severity": "Medium", "tier": "confirmed"}),
        json!({"file": "src/a.rs", "title": "refuted", "severity": "Medium", "tier": "refuted"}),
        json!({"file": "src/lib.rs", "line": 0, "title": "reverified", "severity": "High", "tier": "unverified"}),
    ];
    let rows: Vec<(String, String)> = ledger(&chain, &settled, &[], false)
        .into_iter()
        .map(|r| (r.title, r.disposition))
        .collect();
    let want = [
        ("new", "open"),
        ("reverified", "open"),
        ("resolved", "open"),
        ("pending", "open"),
        ("set aside", "rejected"),
        ("deferral gone", "open"),
        ("dropped", "open"),
        ("old", "closed"),
    ]
    .map(|(t, d)| (t.to_owned(), d.to_owned()));
    assert_eq!(rows, want);
}

/// A prior an adjudicator judged resolved, reopened by a round that did not finish, carries none of
/// that adjudicator's note.
#[test]
fn a_reopened_resolved_prior_drops_its_adjudicators_note() {
    let mut p = prior("resolved", "open", Fate::Resolved);
    p.row.why = "it breaks — resolved: the guard returns early".into();
    let chain = Chain {
        priors: vec![p],
        ..Chain::default()
    };
    let rows = ledger(&chain, &[], &[], false);
    assert_eq!(rows[0].why, "it breaks");
}

/// A dropped finding the memory set aside in this round is the memory's row, not a second one.
#[test]
fn a_dropped_finding_the_memory_set_aside_is_left_to_its_row() {
    let chain = Chain {
        dropped: vec![LedgerRow {
            file: "src/a.rs".into(),
            title: "undocumented".into(),
            disposition: "open".into(),
            ..LedgerRow::default()
        }],
        ..Chain::default()
    };
    let aside = [json!({"file": "src/a.rs", "title": "undocumented"})];
    assert_eq!(ledger(&chain, &[], &aside, false), Vec::<LedgerRow>::new());
}

/// A dropped finding found again in its own words is this round's, though its line moved; another
/// defect under its rule elsewhere in its file is not it, nor one that now sits on its old line.
#[test]
fn a_dropped_finding_is_found_again_by_its_words_never_its_rule_or_old_line() {
    let dropped = LedgerRow {
        file: "src/a.rs".into(),
        line: 3,
        rule_id: "R".into(),
        title: "f returns one, not zero".into(),
        disposition: "open".into(),
        ..LedgerRow::default()
    };
    let chain = Chain {
        dropped: vec![dropped],
        ..Chain::default()
    };
    let moved = json!({"file": "src/a.rs", "line": 40, "ruleId": "R", "title": "f returns one not zero", "tier": "confirmed"});
    assert_eq!(
        ledger(&chain, &[moved], &[], false).len(),
        1,
        "the settled one alone"
    );
    let other = json!({"file": "src/a.rs", "line": 40, "ruleId": "R", "title": "an unwrap on the read", "tier": "confirmed"});
    assert_eq!(ledger(&chain, &[other], &[], false).len(), 2, "both");
    let on_its_line = json!({"file": "src/a.rs", "line": 3, "ruleId": "R", "title": "an unwrap on the read", "tier": "confirmed"});
    assert_eq!(
        ledger(&chain, &[on_its_line], &[], false).len(),
        2,
        "both, by a stale line"
    );
}

/// Two findings of one gate tool in one file under one catalog rule are told apart by the tool's own
/// lint, however alike their titles: the other lint's finding is not the dropped one found again.
#[test]
fn a_dropped_tool_finding_is_not_found_again_by_another_lint_of_the_tool() {
    let dropped = LedgerRow {
        file: "src/a.rs".into(),
        line: 3,
        rule_id: "R".into(),
        source: "clippy".into(),
        tool_rule: "clippy::unwrap_used".into(),
        title: "called unwrap on a Result value".into(),
        disposition: "open".into(),
        ..LedgerRow::default()
    };
    let chain = Chain {
        dropped: vec![dropped],
        ..Chain::default()
    };
    let other_lint = json!({"file": "src/a.rs", "line": 3, "ruleId": "R", "source": "clippy",
        "toolRule": "clippy::expect_used", "title": "called expect on a Result value", "tier": "confirmed"});
    assert_eq!(ledger(&chain, &[other_lint], &[], false).len(), 2, "both");
    let same_lint = json!({"file": "src/a.rs", "line": 7, "ruleId": "R", "source": "clippy",
        "toolRule": "clippy::unwrap_used", "title": "called unwrap on a Result value", "tier": "confirmed"});
    assert_eq!(
        ledger(&chain, &[same_lint], &[], false).len(),
        1,
        "the same lint's, found again"
    );
}

#[test]
fn a_dropped_finding_is_not_superseded_by_an_unverified_or_refuted_finding() {
    let dropped = LedgerRow {
        file: "src/a.rs".into(),
        line: 3,
        severity: "High".into(),
        tier: "confirmed".into(),
        title: "missing bounds check".into(),
        disposition: "open".into(),
        ..LedgerRow::default()
    };
    let chain = Chain {
        dropped: vec![dropped],
        ..Chain::default()
    };
    let unverified = json!({
        "file": "src/a.rs", "line": 3, "severity": "High",
        "title": "missing bounds check", "tier": "unverified"
    });
    let rows = ledger(&chain, &[unverified], &[], false);
    assert_eq!(
        rows.len(),
        1,
        "equal severity should not duplicate: {rows:?}"
    );
    assert_eq!(rows[0].tier, "confirmed");
    let refuted = json!({
        "file": "src/a.rs", "line": 3, "severity": "High",
        "title": "missing bounds check", "tier": "refuted"
    });
    let rows = ledger(&chain, &[refuted], &[], false);
    assert!(
        rows.iter()
            .any(|r| r.title == "missing bounds check" && r.tier == "confirmed"),
        "refuted finding must not delete dropped row: {rows:?}"
    );

    // Escalated unverified re-find must NEVER evict or downgrade confirmed/suspected/skipped
    // dropped rows (and keeps the escalated unverified row beside them so recovery verifies it).
    for (tier, dropped_sev) in [
        ("confirmed", "Medium"),
        ("suspected", "Medium"),
        ("skipped", "Low"),
    ] {
        let mut kept = serde_json::Map::new();
        kept.insert(crate::verify::ROUTED_SKIP.into(), json!(true));
        let row = LedgerRow {
            file: "src/a.rs".into(),
            line: 3,
            severity: dropped_sev.into(),
            tier: tier.into(),
            title: "missing bounds check".into(),
            disposition: "open".into(),
            kept,
            ..LedgerRow::default()
        };
        let chain = Chain {
            dropped: vec![row],
            ..Chain::default()
        };
        let escalated = json!({
            "file": "src/a.rs", "line": 3, "severity": "High",
            "title": "missing bounds check", "tier": "unverified"
        });
        let rows = ledger(&chain, &[escalated], &[], false);
        assert_eq!(rows.len(), 2, "tier={tier}: {rows:?}");
        let kept_row = rows.iter().find(|r| r.tier == tier).expect("kept row");
        assert_eq!(kept_row.severity, dropped_sev);
        assert_eq!(
            kept_row.kept.get(crate::verify::ROUTED_SKIP),
            Some(&json!(true))
        );
        assert!(
            rows.iter()
                .any(|r| r.tier == "unverified" && r.severity == "High")
        );
    }
}

fn unverified_dropped(file: &str, sev: &str, rule: &str, title: &str) -> LedgerRow {
    let mut kept = serde_json::Map::new();
    kept.insert(crate::verify::ROUTED_SKIP.into(), json!(true));
    LedgerRow {
        file: file.into(),
        line: 1,
        severity: sev.into(),
        tier: "unverified".into(),
        disposition: "open".into(),
        source: "errors".into(),
        rule_id: rule.into(),
        title: title.into(),
        kept,
        ..LedgerRow::default()
    }
}

#[test]
fn dropped_unverified_rows_sync_routed_skip_on_unverified_and_refuted_matches() {
    let chain = Chain {
        dropped: vec![
            unverified_dropped("src/failed.rs", "Low", "SAF-001", "unsafe invariant"),
            unverified_dropped("src/skipped.rs", "Low", "SAF-001", "still light skipped"),
            unverified_dropped(
                "src/refuted.rs",
                "Low",
                "SAF-001",
                "refuted match keeps mark",
            ),
        ],
        ..Chain::default()
    };
    let settled = vec![
        json!({"file": "src/failed.rs", "line": 1, "ruleId": "SAF-001", "title": "unsafe invariant",
               "severity": "Low", "tier": "unverified", "source": "errors"}),
        json!({"file": "src/skipped.rs", "line": 1, "ruleId": "SAF-001", "title": "still light skipped",
               "severity": "Low", "tier": "unverified", "source": "errors", "routedSkip": true}),
        json!({"file": "src/refuted.rs", "line": 1, "ruleId": "SAF-001", "title": "refuted match keeps mark",
               "severity": "Low", "tier": "refuted", "source": "errors"}),
    ];
    let rows = super::finished_ledger(&chain, &settled, &[]);
    assert_eq!(rows.len(), 3, "{rows:?}");
    let at = |file: &str| rows.iter().find(|r| r.file == file).unwrap();
    assert!(
        !at("src/failed.rs")
            .kept
            .contains_key(crate::verify::ROUTED_SKIP)
    );
    assert_eq!(
        at("src/skipped.rs").kept.get(crate::verify::ROUTED_SKIP),
        Some(&json!(true))
    );
    assert_eq!(
        at("src/refuted.rs").kept.get(crate::verify::ROUTED_SKIP),
        Some(&json!(true))
    );
}

#[test]
fn dropped_unverified_rows_supersede_on_severity_route_harm_and_floor_escalation() {
    let mut weak_low = unverified_dropped("src/weak.rs", "Low", "TST-001", "weak floor escalation");
    weak_low.source = "tests".into();
    weak_low
        .kept
        .insert("testGap".into(), json!("weak-assertion"));
    weak_low.kept.insert("regression".into(), json!("r"));
    weak_low
        .kept
        .insert("harmLevel".into(), json!("self-healing"));
    let mut panel_low = unverified_dropped(
        "src/panel.rs",
        "Low",
        "INT-001",
        "pure panel_rank escalation",
    );
    panel_low.source = "correctness".into();
    panel_low.kept.insert("harmLevel".into(), json!("outage"));
    let chain = Chain {
        dropped: vec![
            unverified_dropped("src/sev.rs", "Low", "ERR-003", "severity escalation"),
            unverified_dropped(
                "src/route.rs",
                "Low",
                "ERR-003",
                "same sev route escalation",
            ),
            panel_low,
            unverified_dropped(
                "src/harm.rs",
                "Medium",
                "ERR-003",
                "must-fix harm escalation",
            ),
            unverified_dropped("src/floor.rs", "Low", "REC-001", "path floor escalation"),
            weak_low,
        ],
        ..Chain::default()
    };
    let settled = vec![
        json!({"file": "src/sev.rs", "line": 1, "ruleId": "ERR-003", "title": "severity escalation",
               "severity": "High", "tier": "unverified", "source": "errors"}),
        json!({"file": "src/route.rs", "line": 1, "ruleId": "ERR-003", "title": "same sev route escalation",
               "severity": "Low", "tier": "unverified", "source": "errors", "harmLevel": "outage"}),
        json!({"file": "src/panel.rs", "line": 1, "ruleId": "INT-001", "title": "pure panel_rank escalation",
               "severity": "Low", "tier": "unverified", "source": "correctness",
               "sources": ["correctness", "intent"], "harmLevel": "outage"}),
        json!({"file": "src/harm.rs", "line": 1, "ruleId": "ERR-003", "title": "must-fix harm escalation",
               "severity": "Medium", "tier": "unverified", "source": "errors", "harmLevel": "outage"}),
        json!({"file": "src/floor.rs", "line": 1, "ruleId": "REC-001", "title": "path floor escalation",
               "severity": "Low", "tier": "unverified", "source": "reconciler",
               "deletionOrRecoveryPath": true, "harmLevel": "operator-recovery"}),
        json!({"file": "src/weak.rs", "line": 1, "ruleId": "TST-001", "title": "weak floor escalation",
               "severity": "Medium", "tier": "unverified", "source": "tests",
               "testGap": "weak-assertion", "regression": "r", "harmLevel": "operator-recovery"}),
    ];
    let rows = super::finished_ledger(&chain, &settled, &[]);
    assert_eq!(rows.len(), 6, "{rows:?}");
    let at = |file: &str| rows.iter().find(|r| r.file == file).unwrap();
    assert_eq!(at("src/sev.rs").severity, "High");
    assert_eq!(
        at("src/route.rs").kept.get("harmLevel"),
        Some(&json!("outage"))
    );
    assert_eq!(
        at("src/panel.rs").sources,
        Some(vec![json!("correctness"), json!("intent")])
    );
    assert_eq!(
        at("src/harm.rs").kept.get("harmLevel"),
        Some(&json!("outage"))
    );
    assert_eq!(
        at("src/floor.rs").kept.get("deletionOrRecoveryPath"),
        Some(&json!(true))
    );
    assert_eq!(
        at("src/weak.rs").kept.get("harmLevel"),
        Some(&json!("operator-recovery"))
    );
}

#[test]
fn dropped_unfloored_or_demoted_low_does_not_suppress_floored_medium_refind() {
    let mut kept = serde_json::Map::new();
    kept.insert("deletionOrRecoveryPath".into(), json!(true));
    kept.insert("harmLevel".into(), json!("operator-recovery"));

    // 1. Legacy unfloored `unverified` Low dropped row is replaced by newly floored Medium `f`.
    let legacy_unverified = LedgerRow {
        file: "src/lib.rs".into(),
        line: 2,
        severity: "Low".into(),
        tier: "unverified".into(),
        disposition: "open".into(),
        source: "reconciler".into(),
        rule_id: "REC-001".into(),
        title: "floored low".into(),
        kept: kept.clone(),
        ..LedgerRow::default()
    };
    let floored_med = json!({
        "file": "src/lib.rs", "line": 2, "ruleId": "REC-001", "title": "floored low",
        "severity": "Medium", "tier": "unverified", "source": "reconciler",
        "deletionOrRecoveryPath": true, "harmLevel": "operator-recovery"
    });
    let chain = Chain {
        dropped: vec![legacy_unverified],
        ..Chain::default()
    };
    let rows = super::finished_ledger(&chain, std::slice::from_ref(&floored_med), &[]);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].severity, "Medium");

    // 2. Confirmed reach-demoted Low dropped row stays confirmed AND keeps floored Medium `f`.
    let demoted_confirmed = LedgerRow {
        file: "src/lib.rs".into(),
        line: 2,
        severity: "Low".into(),
        tier: "confirmed".into(),
        disposition: "open".into(),
        source: "reconciler".into(),
        rule_id: "REC-001".into(),
        title: "floored low".into(),
        kept,
        ..LedgerRow::default()
    };
    let chain = Chain {
        dropped: vec![demoted_confirmed],
        ..Chain::default()
    };
    let rows = super::finished_ledger(&chain, &[floored_med], &[]);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(
        rows.iter()
            .any(|r| r.tier == "confirmed" && r.severity == "Low")
    );
    assert!(
        rows.iter()
            .any(|r| r.tier == "unverified" && r.severity == "Medium")
    );
}

#[test]
fn keep_dropped_preserves_both_rows_when_dropped_and_refind_are_incomparable() {
    // 1. Strict-mode maintainability Medium (`none`) vs correctness Medium (`operator-recovery`).
    let mut maint = unverified_dropped("src/a.rs", "Medium", "MNT-001", "tangled control flow");
    maint.source = "maintainability".into();
    maint.kept.insert("harmLevel".into(), json!("none"));
    let corr = json!({"file": "src/a.rs", "line": 1, "ruleId": "MNT-001",
        "title": "tangled control flow", "severity": "Medium", "tier": "unverified",
        "source": "correctness", "harmLevel": "operator-recovery"});
    let rows = super::finished_ledger(
        &Chain {
            dropped: vec![maint],
            ..Chain::default()
        },
        &[corr],
        &[],
    );
    assert_eq!(
        rows.len(),
        2,
        "incomparable strict-maint vs correctness keeps both: {rows:?}"
    );

    // 2. Disjoint must-fix claims (`outage` vs `security`).
    let mut outage = unverified_dropped("src/b.rs", "Medium", "ERR-003", "retry drops error");
    outage.kept.insert("harmLevel".into(), json!("outage"));
    let sec = json!({"file": "src/b.rs", "line": 1, "ruleId": "ERR-003",
        "title": "retry drops error", "severity": "Medium", "tier": "unverified",
        "source": "errors", "harmLevel": "security"});
    let rows = super::finished_ledger(
        &Chain {
            dropped: vec![outage],
            ..Chain::default()
        },
        &[sec],
        &[],
    );
    assert_eq!(
        rows.len(),
        2,
        "incomparable outage vs security keeps both: {rows:?}"
    );

    // 3. Non-metric High code defect vs metric Low complexity finding.
    let mut non_metric = unverified_dropped("src/c.rs", "High", "API-001", "parse nesting depth");
    non_metric.kept.insert("harmLevel".into(), json!("outage"));
    let metric = json!({"file": "src/c.rs", "line": 1, "ruleId": "API-001",
        "title": "parse nesting depth", "severity": "Low", "tier": "unverified",
        "source": "complexity", "metrics": {"loc": 300}});
    let rows = super::finished_ledger(
        &Chain {
            dropped: vec![non_metric],
            ..Chain::default()
        },
        &[metric],
        &[],
    );
    assert_eq!(
        rows.len(),
        2,
        "non-metric High must not be evicted by metric Low: {rows:?}"
    );
}

#[test]
fn keep_dropped_strips_routed_skip_on_eviction_and_guards_suppressed_refinds() {
    // 1. Unskipped full-depth verifiable Low evicted by light-skipped `routedSkip: true` re-find
    // inherits unjudged status (`routedSkip` stripped on `src/d.rs`), while a sibling light-skipped
    // dropped row (`src/d2.rs`, WITH `routedSkip: true`) evicted by a stronger light-skipped re-find
    // preserves `routedSkip: true`.
    let mut unskipped = unverified_dropped("src/d.rs", "Low", "SAF-001", "unwrap on empty");
    unskipped.kept.remove(crate::verify::ROUTED_SKIP);
    let skipped_d = unverified_dropped("src/d2.rs", "Low", "SAF-001", "other skipped low");
    let light_skipped_stronger = json!({"file": "src/d.rs", "line": 1, "ruleId": "SAF-001",
        "title": "unwrap on empty", "severity": "Low", "tier": "unverified",
        "source": "errors", "harmLevel": "outage", "routedSkip": true});
    let light_skipped_sibling = json!({"file": "src/d2.rs", "line": 1, "ruleId": "SAF-001",
        "title": "other skipped low", "severity": "Low", "tier": "unverified",
        "source": "errors", "harmLevel": "outage", "routedSkip": true});
    let rows = super::finished_ledger(
        &Chain {
            dropped: vec![unskipped, skipped_d],
            ..Chain::default()
        },
        &[light_skipped_stronger, light_skipped_sibling],
        &[],
    );
    assert_eq!(rows.len(), 2, "{rows:?}");
    let d1_row = rows.iter().find(|r| r.file == "src/d.rs").unwrap();
    let d2_row = rows.iter().find(|r| r.file == "src/d2.rs").unwrap();
    assert_eq!(d1_row.kept.get("harmLevel"), Some(&json!("outage")));
    assert!(!d1_row.kept.contains_key(crate::verify::ROUTED_SKIP));
    assert_eq!(d2_row.kept.get("harmLevel"), Some(&json!("outage")));
    assert_eq!(
        d2_row.kept.get(crate::verify::ROUTED_SKIP),
        Some(&json!(true))
    );

    // 2. Eviction must not fire when `f` itself is suppressed by another dropped row `d2`.
    let mut d1 = unverified_dropped("src/e.rs", "Low", "ERR-003", "retry drops error");
    d1.symbol = "fn alpha".into();
    let d2 = LedgerRow {
        file: "src/e.rs".into(),
        line: 50,
        symbol: "fn beta".into(),
        severity: "High".into(),
        tier: "confirmed".into(),
        disposition: "open".into(),
        source: "errors".into(),
        rule_id: "ERR-003".into(),
        title: "retry drops error".into(),
        ..LedgerRow::default()
    };
    let med_no_sym = json!({"file": "src/e.rs", "line": 1, "ruleId": "ERR-003",
        "title": "retry drops error", "severity": "Medium", "tier": "unverified", "source": "errors"});
    let rows = super::finished_ledger(
        &Chain {
            dropped: vec![d1, d2],
            ..Chain::default()
        },
        &[med_no_sym],
        &[],
    );
    assert_eq!(
        rows.len(),
        2,
        "d1 must not be dropped when f is suppressed by d2: {rows:?}"
    );
    assert!(rows.iter().any(|r| r.symbol == "fn alpha"));
    assert!(
        rows.iter()
            .any(|r| r.symbol == "fn beta" && r.tier == "confirmed")
    );

    // 3. A superseded `confirmed` dropped row in `evicted_dropped` must NOT strip `routedSkip`
    // from an unrelated light-skipped `unverified` finding sharing `(file, ruleId, title)`.
    let confirmed_d = LedgerRow {
        file: "src/f.rs".into(),
        line: 10,
        symbol: "fn alpha".into(),
        severity: "High".into(),
        tier: "confirmed".into(),
        disposition: "open".into(),
        source: "errors".into(),
        rule_id: "ERR-003".into(),
        title: "retry drops error".into(),
        ..LedgerRow::default()
    };
    let verified_alpha = json!({"file": "src/f.rs", "line": 10, "symbol": "fn alpha",
        "ruleId": "ERR-003", "title": "retry drops error", "severity": "High",
        "tier": "confirmed", "source": "errors"});
    let light_skipped_unrelated = json!({"file": "src/f.rs", "line": 50, "symbol": "",
        "ruleId": "ERR-003", "title": "retry drops error", "severity": "Low",
        "tier": "unverified", "source": "errors", "routedSkip": true});
    let rows = super::finished_ledger(
        &Chain {
            dropped: vec![confirmed_d],
            ..Chain::default()
        },
        &[verified_alpha, light_skipped_unrelated],
        &[],
    );
    let skipped_row = rows
        .iter()
        .find(|r| r.tier == "unverified")
        .expect("light-skipped unverified row");
    assert_eq!(
        skipped_row.kept.get(crate::verify::ROUTED_SKIP),
        Some(&json!(true))
    );
}

#[test]
fn file_saved_ignores_not_found_and_reports_corrupt_state_as_unlinked() {
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(super::file_saved(empty.path()), None);
    std::fs::write(empty.path().join("state.json"), "{not-valid-json").unwrap();
    let err = super::file_saved(empty.path());
    assert!(
        err.as_deref()
            .is_some_and(|s| s.starts_with(super::NOT_LEFT)),
        "expected unlinked error for corrupt state, got {err:?}"
    );
}

#[test]
fn a_red_gated_run_files_no_incomplete_round_link() {
    let dir = tempfile::tempdir().unwrap();
    let mut run: crate::state::RunState = serde_json::from_value(json!({
        "version": crate::state::STATE_VERSION,
        "context": {"repo": dir.path(), "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "scout", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [],
        "chain": {"repo": "/r", "branch": "feat", "round": 2}
    }))
    .unwrap();
    run.gate.tracks.push(crate::gate::Track {
        profile: "rust".into(),
        status: crate::gate::Status::Fail,
        failed_checks: vec!["clippy".into()],
        ..crate::gate::Track::default()
    });
    assert!(run.gate.exit().is_some());
    super::file(dir.path(), &run).unwrap();
    assert!(
        !crate::chain::record_path(dir.path()).exists(),
        "red-gated run must not leave an incomplete round.json"
    );
}

#[test]
fn a_post_verification_stop_with_empty_settled_does_not_resurrect_findings() {
    let dir = tempfile::tempdir().unwrap();
    for phase in ["critic", "critic-lenses", "match", "rules"] {
        let sub = dir.path().join(phase);
        std::fs::create_dir_all(&sub).unwrap();
        let run: crate::state::RunState = serde_json::from_value(json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": sub, "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": ["src/a.rs"], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": phase, "tasks": [],
            "rounds": {"round": 1, "pool": [{"file": "src/a.rs", "line": 1, "severity": "High", "title": "absorbed"}], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [{"file": "src/a.rs", "line": 1, "severity": "High", "title": "absorbed"}],
            "settled": [], "notes": [], "notRun": [],
            "chain": {"repo": "/r", "branch": "feat", "round": 2}
        }))
        .unwrap();
        super::file(&sub, &run).unwrap();
        let text = std::fs::read_to_string(crate::chain::record_path(&sub)).unwrap();
        let link: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            link["ledger"].as_array().unwrap().len(),
            0,
            "phase {phase} must not resurrect absorbed findings: {link}"
        );
    }
}

#[test]
fn a_reopened_reverify_prior_keeps_its_skipped_tier_before_verification_finishes() {
    let dir = tempfile::tempdir().unwrap();
    let run: crate::state::RunState = serde_json::from_value(json!({
        "version": crate::state::STATE_VERSION,
        "context": {"repo": dir.path(), "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": ["src/a.rs"], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "verify", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [{"file": "src/a.rs", "line": 5, "severity": "High", "title": "reopened skipped"}],
        "settled": [], "notes": [], "notRun": [],
        "chain": {
            "repo": "/r", "branch": "feat", "round": 2,
            "priors": [{
                "row": {
                    "file": "src/a.rs", "line": 5, "severity": "High",
                    "tier": "skipped", "disposition": "open", "title": "reopened skipped"
                },
                "fate": "reverify"
            }]
        }
    }))
    .unwrap();
    super::file(dir.path(), &run).unwrap();
    let text = std::fs::read_to_string(crate::chain::record_path(dir.path())).unwrap();
    let link: serde_json::Value = serde_json::from_str(&text).unwrap();
    let rows = link["ledger"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        1,
        "expected single preserved skipped row: {rows:?}"
    );
    assert_eq!(rows[0]["tier"], json!("skipped"), "{rows:?}");
    assert_eq!(rows[0]["disposition"], json!("open"), "{rows:?}");
}

#[test]
fn an_incomplete_link_preserves_the_runs_path_scope() {
    let dir = tempfile::tempdir().unwrap();
    let run: crate::state::RunState = serde_json::from_value(json!({
        "version": crate::state::STATE_VERSION,
        "context": {"repo": dir.path(), "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [],
        "chain": {"repo": "/r", "branch": "feat", "scope": "crates/api", "round": 1}
    }))
    .unwrap();
    super::file(dir.path(), &run).unwrap();
    let text = std::fs::read_to_string(crate::chain::record_path(dir.path())).unwrap();
    let link: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(link["scope"], json!("crates/api"), "{link}");
}

#[test]
fn carry_from_preserves_commit_even_when_repo_is_gone_and_omits_uncheckable() {
    let dir = tempfile::tempdir().unwrap();
    let make_run = |carry: crate::rereview::CarryFrom| {
        let mut run: crate::state::RunState = serde_json::from_value(json!({
            "version": crate::state::STATE_VERSION,
            "context": {
                "repo": dir.path().join("deleted-worktree"),
                "base": "origin/main",
                "spec": "",
                "craftRoot": null,
                "craftVersion": null,
                "reReview": "rescan"
            },
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "lenses", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": [],
            "chain": {"repo": "/r", "branch": "feat", "round": 3}
        }))
        .unwrap();
        run.chain.prior = Some(crate::rereview::PriorRun {
            dir: "/r2".into(),
            round: 2,
            head: "2222222222222222222222222222222222222222".into(),
            incomplete: true,
            carry_from: carry,
            ..crate::rereview::PriorRun::default()
        });
        run
    };

    let preserved = "1111111111111111111111111111111111111111";
    let sub_commit = dir.path().join("commit");
    std::fs::create_dir_all(&sub_commit).unwrap();
    let run_commit = make_run(crate::rereview::CarryFrom::Commit(preserved.into()));
    super::file(&sub_commit, &run_commit).unwrap();
    let link_commit: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(crate::chain::record_path(&sub_commit)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        link_commit["carryFrom"],
        json!(preserved),
        "CarryFrom::Commit must be preserved even when the original worktree is gone: {link_commit}"
    );

    let sub_uncheckable = dir.path().join("uncheckable");
    std::fs::create_dir_all(&sub_uncheckable).unwrap();
    let run_uncheckable = make_run(crate::rereview::CarryFrom::Uncheckable);
    super::file(&sub_uncheckable, &run_uncheckable).unwrap();
    let link_uncheckable: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(crate::chain::record_path(&sub_uncheckable)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        link_uncheckable.get("carryFrom"),
        None,
        "CarryFrom::Uncheckable must omit carryFrom so next round also fails closed: {link_uncheckable}"
    );

    // `read_from` must also preserve the recorded commit SHA when `run.context.repo` is gone.
    let sub_fixes = dir.path().join("fixes-missing-repo");
    std::fs::create_dir_all(&sub_fixes).unwrap();
    let mut run_fixes = make_run(crate::rereview::CarryFrom::Commit(preserved.into()));
    run_fixes.context.re_review = crate::prompts::ReScope::Fixes;
    run_fixes.chain.prior.as_mut().unwrap().since =
        "3333333333333333333333333333333333333333".into();
    super::file(&sub_fixes, &run_fixes).unwrap();
    let link_fixes: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(crate::chain::record_path(&sub_fixes)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        link_fixes["from"],
        json!("3333333333333333333333333333333333333333"),
        "read_from must preserve prior.read_from() when the original worktree is gone: {link_fixes}"
    );
    assert_eq!(link_fixes["carryFrom"], json!(preserved), "{link_fixes}");
}

#[test]
fn finished_ledger_preserves_skipped_reverify_when_verifier_failed_and_drops_refuted() {
    let mut failed_prior = prior("missing bounds check on index", "open", Fate::Reverify);
    failed_prior.row.tier = crate::memory::SKIPPED.into();
    let mut refuted_prior = prior("unwrap on empty config", "open", Fate::Reverify);
    refuted_prior.row.tier = crate::memory::SKIPPED.into();
    let chain = Chain {
        priors: vec![failed_prior, refuted_prior],
        ..Chain::default()
    };
    let settled = [
        json!({
            "file": "src/lib.rs", "line": 0, "severity": "High",
            "title": "missing bounds check on index", "tier": "unverified"
        }),
        json!({
            "file": "src/lib.rs", "line": 0, "severity": "High",
            "title": "unwrap on empty config", "tier": "refuted"
        }),
    ];
    let rows = super::finished_ledger(&chain, &settled, &[]);
    assert_eq!(
        rows.len(),
        1,
        "only failed-verifier prior preserved: {rows:?}"
    );
    assert_eq!(rows[0].title, "missing bounds check on index");
    assert_eq!(rows[0].tier, crate::memory::SKIPPED);
    assert_eq!(rows[0].disposition, "open");
}

#[test]
fn finished_ledger_preserves_skipped_reverify_on_thinned_refutation_and_drops_unthinned() {
    let mut thinned_prior = prior("thinned panel refutation", "open", Fate::Reverify);
    thinned_prior.row.tier = crate::memory::SKIPPED.into();
    let mut decisive_prior = prior("decisive refutation", "open", Fate::Reverify);
    decisive_prior.row.tier = crate::memory::SKIPPED.into();
    let mut zero_discarded_prior = prior("zero discarded refutation", "open", Fate::Reverify);
    zero_discarded_prior.row.tier = crate::memory::SKIPPED.into();
    let chain = Chain {
        priors: vec![thinned_prior, decisive_prior, zero_discarded_prior],
        ..Chain::default()
    };
    let settled = [
        json!({
            "file": "src/lib.rs", "line": 0, "severity": "High",
            "title": "thinned panel refutation", "tier": "refuted", "votesDiscarded": 1
        }),
        json!({
            "file": "src/lib.rs", "line": 0, "severity": "High",
            "title": "decisive refutation", "tier": "refuted"
        }),
        json!({
            "file": "src/lib.rs", "line": 0, "severity": "High",
            "title": "zero discarded refutation", "tier": "refuted", "votesDiscarded": 0
        }),
    ];
    let rows = super::finished_ledger(&chain, &settled, &[]);
    assert_eq!(
        rows.len(),
        1,
        "only thinned-refutation prior must be preserved: {rows:?}"
    );
    assert_eq!(rows[0].title, "thinned panel refutation");
    assert_eq!(rows[0].tier, crate::memory::SKIPPED);
    assert_eq!(rows[0].disposition, "open");
}

/// An incomplete link keeps the summary of what its run named only — no rows of it stand in its
/// ledger —, never of what a `fresh` run set aside with its rows, which the next round judges
/// (realm @nick/craft, node #1059).
#[test]
fn a_link_keeps_the_summary_only_of_findings_it_carries_no_rows_of() {
    let named = crate::rereview::NotCarried {
        open: 1,
        ..crate::rereview::NotCarried::default()
    };
    let mut c = Chain {
        not_carried: Some(named.clone()),
        ..Chain::default()
    };
    assert_eq!(super::named_only(&c), Some(named.clone()));
    c.dropped = vec![prior("dropped", "open", Fate::Pending).row];
    assert_eq!(super::named_only(&c), None);
    assert_eq!(super::named_only(&Chain::default()), None);
    // With the rows kept, only what that round itself still named travels as a name.
    let earlier = crate::rereview::NotCarried {
        round: 1,
        open: 3,
        ..crate::rereview::NotCarried::default()
    };
    c.not_carried = Some(crate::rereview::NotCarried {
        earlier: Some(Box::new(earlier.clone())),
        ..named
    });
    assert_eq!(super::named_only(&c), Some(earlier));
}
