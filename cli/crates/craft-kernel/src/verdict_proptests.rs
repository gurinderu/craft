use proptest::prelude::*;

use super::*;

fn arb_severity() -> impl Strategy<Value = Severity> {
    prop_oneof![
        Just(Severity::Info),
        Just(Severity::Low),
        Just(Severity::Medium),
        Just(Severity::High),
        Just(Severity::Critical),
    ]
}

fn arb_harm_level() -> impl Strategy<Value = HarmLevel> {
    prop::sample::select(HarmLevel::ALL.to_vec())
}

fn arb_tier() -> impl Strategy<Value = Tier> {
    prop_oneof![
        Just(Tier::Confirmed),
        Just(Tier::Suspected),
        Just(Tier::Refuted),
        Just(Tier::Unverified),
    ]
}

fn arb_test_gap() -> impl Strategy<Value = TestGap> {
    prop_oneof![
        Just(TestGap::None),
        Just(TestGap::Missing),
        Just(TestGap::WeakAssertion),
    ]
}

fn arb_finding() -> impl Strategy<Value = FindingVerdict> {
    (arb_tier(), arb_severity(), any::<bool>()).prop_map(|(tier, severity, maintainability)| {
        FindingVerdict {
            tier,
            severity,
            maintainability,
        }
    })
}

fn arb_caps() -> impl Strategy<Value = VerdictCaps> {
    (
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(strict, gate_cap, gap_cap, reduced, incomplete, partial_coverage)| VerdictCaps {
                strict,
                gate_cap,
                gap_cap,
                reduced,
                incomplete,
                partial_coverage,
            },
        )
}

fn arb_vote() -> impl Strategy<Value = Vote> {
    (any::<bool>(), any::<bool>(), any::<bool>(), any::<bool>()).prop_map(
        |(refuted, cited_line_matches, reachable, premise_supported)| Vote {
            refuted,
            cited_line_matches,
            reachable,
            premise_supported,
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn verdict_product_guarantees_hold(
        findings in prop::collection::vec(arb_finding(), 0..=16),
        caps in arb_caps(),
    ) {
        let v = compute_verdict(&findings, caps);

        let has_confirmed_high_or_crit = findings.iter().any(|f| {
            f.tier == Tier::Confirmed && matches!(f.severity, Severity::High | Severity::Critical)
        });
        if has_confirmed_high_or_crit {
            prop_assert!(v.is_block());
        }
        if caps.incomplete {
            prop_assert!(!v.is_approve());
            prop_assert!(v.is_incomplete());
        }
        if caps.reduced || caps.gate_cap || caps.gap_cap {
            prop_assert!(!v.is_approve());
        }
    }

    #[test]
    fn cap_severity_respects_harm_ceiling_and_test_strength_hold(
        raw in arb_severity(),
        harm in prop::option::of(arb_harm_level()),
        test_strength_only in any::<bool>(),
        test_gap in arb_test_gap(),
        strict_maint in any::<bool>(),
    ) {
        let out = cap_severity(raw, harm, test_strength_only, test_gap, strict_maint);
        prop_assert!(out <= raw);

        if !strict_maint && let Some(top) = harm_ceiling(harm, test_gap) {
            prop_assert!(out <= top);
        }

        let kept_harm = matches!(harm, Some(HarmLevel::Security | HarmLevel::DataLoss));
        if test_strength_only && !kept_harm && !matches!(test_gap, TestGap::Missing) {
            prop_assert!(out <= Severity::Low);
        }
    }

    #[test]
    fn quorum_never_confirms_without_required_votes(
        votes in prop::collection::vec(arb_vote(), 0..=12),
    ) {
        let d = tier_from_votes(&votes);
        if votes.is_empty() {
            prop_assert_eq!(d.tier, Tier::Unverified);
            return Ok(());
        }
        let n = votes.len();
        let need = n.div_ceil(2);
        let refutes = votes.iter().filter(|v| v.refuted).count();
        let cited = votes.iter().filter(|v| v.cited_line_matches).count();
        let premises = votes.iter().filter(|v| v.premise_supported).count();
        let reachable = votes.iter().filter(|v| v.reachable).count();

        if d.tier == Tier::Confirmed {
            prop_assert_eq!(refutes, 0);
            prop_assert!(cited >= need);
            prop_assert!(premises >= need);
            prop_assert!(!d.premise_demoted);
            if !d.reach_demoted {
                prop_assert!(reachable >= need);
            }
        }
        if cited < need || refutes * 2 > n {
            prop_assert_eq!(d.tier, Tier::Refuted);
        }
    }
}
