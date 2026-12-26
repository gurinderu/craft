use serde_json::json;

use super::claims_cover;

#[test]
fn claims_cover_enforces_exact_panel_harm_membership_and_extra_lower_claims() {
    // 1. Disjoint must-fix claims: `panel_harm` discards unlisted levels, so `irreversible` or
    // cited `repo-rule` cannot cover `outage`/`intent-unmet`, and `security` cannot cover `data-loss`.
    let irr_low = json!({"severity": "Low", "source": "errors", "ruleId": "ERR-003", "harmLevel": "irreversible"});
    let outage_low =
        json!({"severity": "Low", "source": "errors", "ruleId": "ERR-003", "harmLevel": "outage"});
    let intent_low = json!({"severity": "Low", "source": "errors", "ruleId": "ERR-003", "harmLevel": "intent-unmet"});
    let repo_rule_low = json!({"severity": "Low", "source": "errors", "ruleId": "ERR-003",
        "harmLevel": "repo-rule", "repoRule": {"file": "AGENTS.md", "text": "r"}});
    let sec_med = json!({"severity": "Medium", "source": "errors", "harmLevel": "security"});
    let dl_med = json!({"severity": "Medium", "source": "errors", "harmLevel": "data-loss"});
    assert!(!claims_cover(&irr_low, &outage_low));
    assert!(!claims_cover(&irr_low, &intent_low));
    assert!(!claims_cover(&repo_rule_low, &outage_low));
    assert!(!claims_cover(&sec_med, &dl_med));

    // 2. Host carrying every claim of `f` plus an extra must-fix claim DOES cover `f`.
    let dl_and_outage = json!({"severity": "Medium", "source": "errors", "harmLevel": "data-loss",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "outage"}]});
    let outage_med = json!({"severity": "Medium", "source": "errors", "harmLevel": "outage"});
    assert!(claims_cover(&dl_and_outage, &outage_med));

    // 3. Extra lower-ceiling claim on `host` not in `f` fails even when `h_worst == f_worst`.
    let high_self = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "self-healing"}]});
    let high_text = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "text"}]});
    let high_op_text = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "operator-recovery"}, {"harmLevel": "text"}]});
    let high_outage = json!({"severity": "High", "source": "errors", "harmLevel": "outage"});
    assert!(!claims_cover(&high_self, &high_text));
    assert!(!claims_cover(&high_op_text, &high_text));
    assert!(claims_cover(&high_outage, &high_op_text));

    // 4. `NO_LEVEL` (`"none"`) votes are discarded by `panel_harm`, so an extra `"none"` claim on
    // `host` cannot cap `host` below `f`.
    let high_outage_none = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "none"}]});
    assert!(claims_cover(&high_outage_none, &high_outage));
    let none_claims = super::verifiable(&high_outage_none);
    assert_eq!(
        super::outcome_rank(
            &high_outage_none,
            &none_claims,
            Some(("none", false)),
            false
        ),
        1
    );

    // 5. Split-level 2-vote deciding pairs: extra higher claim on `host` not in `f` paired with a
    // shared lower-ceiling/held claim confirms the lower claim on `host` while returning `None` on `f`.
    let missing_split_host = json!({"severity": "High", "source": "tests", "testGap": "missing",
        "harmLevel": "data-loss",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "outage"}, {"harmLevel": "intent-unmet"}]});
    let missing_split_f = json!({"severity": "High", "source": "tests", "testGap": "missing",
        "harmLevel": "data-loss",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "intent-unmet"}]});
    assert!(!claims_cover(&missing_split_host, &missing_split_f));
    let high_split_host = json!({"severity": "High", "source": "errors", "harmLevel": "data-loss",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "outage"}, {"harmLevel": "operator-recovery"}]});
    let high_split_f = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "operator-recovery"}]});
    assert!(!claims_cover(&high_split_host, &high_split_f));

    // 6. Isolate `blocks_intent = true` in `claims_cover`: both pass every `blocks_intent = false`
    // vote, differing ONLY on `Some(("intent-unmet", true))` where `host` falls through to
    // `operator-recovery` (Medium) while `f` falls through to cited `repo-rule` (High).
    let intent_op = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet",
        "harmClaims": [{"harmLevel": "intent-unmet"}, {"harmLevel": "operator-recovery"}]});
    let intent_rule_op = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet",
    "harmClaims": [
        {"harmLevel": "intent-unmet"},
        {"harmLevel": "repo-rule", "repoRule": {"file": "AGENTS.md", "text": "r"}},
        {"harmLevel": "operator-recovery"}
    ]});
    assert!(!claims_cover(&intent_op, &intent_rule_op));
}

#[test]
fn claims_cover_enforces_unraised_cap_intent_fallthrough_holds_and_judged_hosts() {
    // 1. Weak-assertion cap (`Medium` vs `High`) pinned directly without `is_weak` masking.
    let weak_sec = json!({"severity": "Medium", "source": "tests", "testGap": "weak-assertion",
        "regression": "r", "harmLevel": "security"});
    let missing_sec = json!({"severity": "Medium", "source": "tests", "testGap": "missing",
        "harmLevel": "security"});
    assert!(!claims_cover(&weak_sec, &missing_sec));

    // 2. Multi-claim High `[intent-unmet, operator-recovery]` falls through to Medium under
    // `blocks_intent = true`, so it cannot cover `High` `outage` or claimless `High`.
    let high_multi = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet",
        "harmClaims": [{"harmLevel": "intent-unmet"}, {"harmLevel": "operator-recovery"}]});
    let multi_claims = super::verifiable(&high_multi);
    assert_eq!(
        super::outcome_rank(
            &high_multi,
            &multi_claims,
            Some(("intent-unmet", true)),
            false
        ),
        2
    );
    assert_eq!(
        super::outcome_rank(
            &high_multi,
            &multi_claims,
            Some(("intent-unmet", false)),
            false
        ),
        1
    );
    let outage_med = json!({"severity": "Medium", "source": "errors", "harmLevel": "outage"});
    let outage_claims = super::verifiable(&outage_med);
    assert_eq!(
        super::outcome_rank(&outage_med, &outage_claims, Some(("outage", true)), false),
        1
    );
    let high_outage = json!({"severity": "High", "source": "errors", "harmLevel": "outage"});
    let high_intent = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet"});
    let high_plain = json!({"severity": "High", "source": "errors"});
    assert!(!claims_cover(&high_multi, &high_outage));
    assert!(!claims_cover(&high_multi, &high_intent));
    assert!(!claims_cover(&high_multi, &high_plain));
    assert!(claims_cover(&high_multi, &high_multi));

    // 3. Held `missing`-test `[outage, intent-unmet]` cannot cover non-test `intent-unmet`.
    let missing_multi = json!({"severity": "Medium", "source": "tests", "testGap": "missing",
        "harmLevel": "intent-unmet",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "intent-unmet"}]});
    let non_test_intent =
        json!({"severity": "Medium", "source": "intent", "harmLevel": "intent-unmet"});
    assert!(!claims_cover(&missing_multi, &non_test_intent));

    // 4. Unraised `cap_rank` isolated (host has NO `none` in `harmClaims`, only `outage`, yet its
    // base `harmLevel: "none"` caps unraised non-strict outcome to Low while `corr_outage` stays
    // Medium unraised).
    let maint_base_none = json!({"severity": "Medium", "source": "maintainability", "harmLevel": "none",
        "harmClaims": [{"harmLevel": "outage"}]});
    let corr_outage = json!({"severity": "Medium", "source": "correctness", "harmLevel": "outage"});
    assert!(!claims_cover(&maint_base_none, &corr_outage));

    // 5. Judged (`confirmed`) dropped hosts get no unverified raise credit, and `test_strength::hold`
    // is applied via `cap_and_hold`.
    let confirmed_low_outage = json!({"severity": "Low", "tier": "confirmed", "source": "errors",
        "ruleId": "ERR-003", "harmLevel": "outage"});
    let unverified_low_outage = json!({"severity": "Low", "tier": "unverified", "source": "errors",
        "ruleId": "ERR-003", "harmLevel": "outage"});
    assert!(!claims_cover(&confirmed_low_outage, &unverified_low_outage));
    let held_med = json!({"severity": "Medium", "source": "tests", "harmLevel": "operator-recovery",
        "testStrengthAtCorrectCode": true});
    let corr_op =
        json!({"severity": "Medium", "source": "correctness", "harmLevel": "operator-recovery"});
    assert!(!claims_cover(&held_med, &corr_op));
}
