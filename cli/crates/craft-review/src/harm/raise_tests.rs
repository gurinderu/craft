use serde_json::json;

use super::claims_cover;

#[test]
fn claims_cover_enforces_exact_effective_claim_sets_and_universal_dominance() {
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

    // 2. Exact effective claim set vs universal dominance: Medium `[data-loss, outage]` has a
    // different claim set than Medium `[outage]` and can land unraised at Medium while `[outage]`
    // raises to High, so it does not cover `[outage]`; identical claim sets cover, and High
    // `[data-loss, outage]` universally dominates Medium `[outage]` (`host_worst == High <= High`).
    let dl_and_outage = json!({"severity": "Medium", "source": "errors", "harmLevel": "data-loss",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "outage"}]});
    let dl_and_outage_high = json!({"severity": "High", "source": "errors", "harmLevel": "data-loss",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "outage"}]});
    let outage_med = json!({"severity": "Medium", "source": "errors", "harmLevel": "outage"});
    assert!(!claims_cover(&dl_and_outage, &outage_med));
    assert!(claims_cover(&dl_and_outage, &dl_and_outage));
    assert!(claims_cover(&dl_and_outage_high, &outage_med));
    assert!(claims_cover(&outage_med, &outage_med));
    assert!(claims_cover(&outage_med, &outage_low));
    let med_plain = json!({"severity": "Medium", "source": "errors"});
    assert!(!claims_cover(&med_plain, &outage_med));
}

#[test]
fn claims_cover_handles_extra_lower_claims_and_no_level() {
    // 1. Extra lower-ceiling claim on `host` not in `f` fails; unconditionally High `host`
    // universally dominates `High` with lower-ceiling claims or claimless `Low`.
    let high_self = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "self-healing"}]});
    let high_text = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "text"}]});
    let high_op_text = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "operator-recovery"}, {"harmLevel": "text"}]});
    let high_outage = json!({"severity": "High", "source": "errors", "harmLevel": "outage"});
    let low_plain = json!({"severity": "Low", "source": "errors"});
    assert!(!claims_cover(&high_self, &high_text));
    assert!(!claims_cover(&high_op_text, &high_text));
    assert!(claims_cover(&high_outage, &high_op_text));
    assert!(claims_cover(&high_outage, &low_plain));

    // 2. `NO_LEVEL` (`"none"`) is unreachable in `panel_harm` without `intent-unmet`, so an extra
    // `"none"` claim on `high_outage_none` is ignored and matches `high_outage`; WITH `intent-unmet`,
    // `"none"` is reachable on `blocks_intent` fallthrough and blocks coverage.
    let high_outage_none = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "none"}]});
    assert!(claims_cover(&high_outage_none, &high_outage));
    assert!(claims_cover(&high_outage, &high_outage_none));
    let high_intent = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet"});
    let high_intent_none = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet",
        "harmClaims": [{"harmLevel": "intent-unmet"}, {"harmLevel": "none"}]});
    assert!(!claims_cover(&high_intent_none, &high_intent));
    assert!(claims_cover(&high_intent, &high_intent_none));
}

#[test]
fn claims_cover_rejects_split_panel_and_intent_fallthrough_counterexamples() {
    // 1. 2-vote split panel with `blocks_intent` fallthrough to `NO_LEVEL`.
    let high_intent_none = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet",
        "harmClaims": [{"harmLevel": "intent-unmet"}, {"harmLevel": "none"}]});
    let split_none_host = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "intent-unmet"}, {"harmLevel": "none"}]});
    let split_none_f = json!({"severity": "High", "source": "errors", "harmLevel": "outage",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "intent-unmet"}, {"harmLevel": "none"}]});
    assert!(!claims_cover(&split_none_host, &split_none_f));
    assert!(!claims_cover(&split_none_f, &high_intent_none));

    // 2. 3-/4-vote split panel (`h_claims ⊂ f_claims`) and missing-test `intent-unmet`
    // intercepting cited `repo-rule`.
    let subset_3vote_host = json!({"severity": "High", "source": "errors", "harmLevel": "data-loss",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "operator-recovery"}]});
    let subset_3vote_f = json!({"severity": "High", "source": "errors", "harmLevel": "data-loss",
        "harmClaims": [{"harmLevel": "data-loss"}, {"harmLevel": "outage"}, {"harmLevel": "operator-recovery"}]});
    assert!(!claims_cover(&subset_3vote_host, &subset_3vote_f));

    let missing_intercept_host = json!({"severity": "High", "source": "tests", "testGap": "missing",
    "harmLevel": "data-loss",
    "harmClaims": [
        {"harmLevel": "data-loss"},
        {"harmLevel": "intent-unmet"},
        {"harmLevel": "repo-rule", "repoRule": {"file": "AGENTS.md", "text": "r"}}
    ]});
    let missing_intercept_f = json!({"severity": "Medium", "source": "tests", "testGap": "missing",
    "harmLevel": "operator-recovery",
    "harmClaims": [
        {"harmLevel": "data-loss"},
        {"harmLevel": "repo-rule", "repoRule": {"file": "AGENTS.md", "text": "r"}}
    ]});
    assert!(!claims_cover(&missing_intercept_host, &missing_intercept_f));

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

    // 3. `intent-unmet` fallthrough difference (`operator-recovery` vs cited `repo-rule`).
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
fn claims_cover_enforces_unraised_cap_and_strict_mode() {
    // 1. Weak-assertion cap (`Medium` vs `High`) pinned directly without `is_weak` masking.
    let weak_sec = json!({"severity": "Medium", "source": "tests", "testGap": "weak-assertion",
        "regression": "r", "harmLevel": "security"});
    let missing_sec = json!({"severity": "Medium", "source": "tests", "testGap": "missing",
        "harmLevel": "security"});
    assert!(!claims_cover(&weak_sec, &missing_sec));

    // 2. Multi-claim High `[intent-unmet, operator-recovery]` can cap to Medium, so it cannot
    // cover `High` `outage`, `High` `intent-unmet`, or claimless `High`, but covers itself.
    let high_multi = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet",
        "harmClaims": [{"harmLevel": "intent-unmet"}, {"harmLevel": "operator-recovery"}]});
    let high_outage = json!({"severity": "High", "source": "errors", "harmLevel": "outage"});
    let high_intent = json!({"severity": "High", "source": "errors", "harmLevel": "intent-unmet"});
    let high_plain = json!({"severity": "High", "source": "errors"});
    assert!(!claims_cover(&high_multi, &high_outage));
    assert!(!claims_cover(&high_multi, &high_intent));
    assert!(!claims_cover(&high_multi, &high_plain));
    assert!(claims_cover(&high_multi, &high_multi));

    // 3. Held `missing`-test `[outage, intent-unmet]` cannot cover non-test `[outage, intent-unmet]`
    // or non-test `intent-unmet`, while non-test `[outage, intent-unmet]` strictly dominates held
    // `missing`-test `[outage, intent-unmet]` pointwise (`High < Medium` on `intent-unmet`).
    let missing_multi = json!({"severity": "Medium", "source": "tests", "testGap": "missing",
        "harmLevel": "intent-unmet",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "intent-unmet"}]});
    let non_test_multi = json!({"severity": "Medium", "source": "intent", "harmLevel": "intent-unmet",
        "harmClaims": [{"harmLevel": "outage"}, {"harmLevel": "intent-unmet"}]});
    let non_test_intent =
        json!({"severity": "Medium", "source": "intent", "harmLevel": "intent-unmet"});
    assert!(!claims_cover(&missing_multi, &non_test_intent));
    assert!(!claims_cover(&missing_multi, &non_test_multi));
    assert!(claims_cover(&non_test_multi, &missing_multi));

    // 4. Both `strict = false` and `strict = true` are enforced (non-strict caps `maint_base_none`
    // to Low unraised; strict spares `maint_med_none` while capping `corr_med_none` to Low).
    let maint_base_none = json!({"severity": "Medium", "source": "maintainability", "harmLevel": "none",
        "harmClaims": [{"harmLevel": "outage"}]});
    let corr_outage = json!({"severity": "Medium", "source": "correctness", "harmLevel": "outage"});
    assert!(!claims_cover(&maint_base_none, &corr_outage));
    let corr_med_none = json!({"severity": "Medium", "source": "correctness", "harmLevel": "none"});
    let maint_med_none =
        json!({"severity": "Medium", "source": "maintainability", "harmLevel": "none"});
    assert!(!claims_cover(&corr_med_none, &maint_med_none));
}

#[test]
fn claims_cover_handles_rule_citation_judged_hosts_and_test_strength_holds() {
    // 1. Same-level uncited vs cited `repo-rule`: uncited cannot cover cited, cited covers uncited.
    let uncited_rule = json!({"severity": "Medium", "source": "errors", "harmLevel": "repo-rule"});
    let cited_rule = json!({"severity": "Medium", "source": "errors", "harmLevel": "repo-rule",
        "repoRule": {"file": "AGENTS.md", "text": "r"}});
    assert!(!claims_cover(&uncited_rule, &cited_rule));
    assert!(claims_cover(&cited_rule, &uncited_rule));

    // 2. Judged (`confirmed`) dropped hosts get no unverified raise credit, cover equal/weaker
    // unverified findings, and `test_strength::hold` is applied via `cap_and_hold`.
    let confirmed_low_outage = json!({"severity": "Low", "tier": "confirmed", "source": "errors",
        "ruleId": "ERR-003", "harmLevel": "outage"});
    let confirmed_high_outage = json!({"severity": "High", "tier": "confirmed", "source": "errors",
        "ruleId": "ERR-003", "harmLevel": "outage"});
    let unverified_low_outage = json!({"severity": "Low", "tier": "unverified", "source": "errors",
        "ruleId": "ERR-003", "harmLevel": "outage"});
    let unverified_low_plain =
        json!({"severity": "Low", "tier": "unverified", "source": "errors", "ruleId": "ERR-003"});
    assert!(!claims_cover(&confirmed_low_outage, &unverified_low_outage));
    assert!(claims_cover(&confirmed_high_outage, &unverified_low_outage));
    assert!(claims_cover(&confirmed_high_outage, &unverified_low_plain));
    let held_med = json!({"severity": "Medium", "source": "tests", "harmLevel": "operator-recovery",
        "testStrengthAtCorrectCode": true});
    let corr_op =
        json!({"severity": "Medium", "source": "correctness", "harmLevel": "operator-recovery"});
    assert!(!claims_cover(&held_med, &corr_op));
}
