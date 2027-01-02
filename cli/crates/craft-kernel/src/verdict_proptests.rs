use proptest::prelude::*;

use super::*;
use crate::specs as spec;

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
    // A refutation is rare, so that a large panel still confirms.
    (
        prop::bool::weighted(0.15),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(refuted, cited_line_matches, reachable, premise_supported)| Vote {
                refuted,
                cited_line_matches,
                reachable,
                premise_supported,
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn a_runs_verdict_is_the_one_its_table_names(
        findings in prop::collection::vec(arb_finding(), 0..=16),
        caps in arb_caps(),
    ) {
        let verdict = compute_verdict(&findings, caps);
        prop_assert_eq!(verdict, spec::verdict::expected_verdict(&findings, caps));
        prop_assert!(spec::verdict::guarantees_hold(&findings, caps, verdict));
        prop_assert_eq!(
            findings_base_verdict(&findings, caps.strict),
            spec::verdict::expected_base(&findings, caps.strict)
        );
    }

    #[test]
    fn a_harms_ceiling_and_the_hold_are_the_ones_their_tables_name(
        severity in arb_severity(),
        harm in prop::option::of(arb_harm_level()),
        gap in arb_test_gap(),
        test_strength_only in any::<bool>(),
        kept_harm in any::<bool>(),
        missing in any::<bool>(),
    ) {
        prop_assert_eq!(harm_ceiling(harm, gap), spec::harm::expected_ceiling(harm, gap));
        let held = spec::harm::Held { test_strength_only, kept_harm, missing };
        let to = hold_test_strength(severity, test_strength_only, kept_harm, missing);
        prop_assert!(spec::harm::hold_is_exact(severity, held, to), "{severity:?} {held:?} -> {to:?}");
        prop_assert_eq!(severity.demote(), spec::harm::expected_demotion(severity));
        prop_assert_eq!(severity.worst_first_rank(), spec::harm::expected_rank(severity));
        if let Some(level) = harm {
            prop_assert_eq!(level.is_never_held(), spec::harm::expected_never_held(level));
        }
    }

    #[test]
    fn a_panels_decision_is_the_one_its_counts_name(
        votes in prop::collection::vec(arb_vote(), 0..=12),
        yes in any::<usize>(),
        total in any::<usize>(),
    ) {
        prop_assert_eq!(tier_from_votes(&votes), spec::quorum::expected_decision(&votes));
        prop_assert_eq!(strict_majority(yes, total), spec::quorum::expected_majority(yes, total));
        let refuted = votes.iter().filter(|v| v.refuted).count();
        prop_assert_eq!(
            strict_majority(refuted, votes.len()),
            spec::quorum::expected_majority(refuted, votes.len())
        );
    }
}
