//! Boundary and exhaustive unit tests executing every formal predicate in `specs/` without Kani.

use craft_kernel::pace::{GIVE_UP_REFUSALS, GIVE_UP_WAIT_MS, LaneConfig, LaneState};
use craft_kernel::verdict::{
    FindingVerdict, HarmLevel, Severity, TestGap, Tier, VerdictCaps, Vote, cap_severity,
    compute_verdict, tier_from_votes,
};

use crate::specs::{pace as pace_spec, verdict as verdict_spec};

const ALL_SEVERITIES: [Severity; 5] = [
    Severity::Info,
    Severity::Low,
    Severity::Medium,
    Severity::High,
    Severity::Critical,
];

const ALL_TIERS: [Tier; 4] = [
    Tier::Confirmed,
    Tier::Suspected,
    Tier::Refuted,
    Tier::Unverified,
];

const ALL_GAPS: [TestGap; 3] = [TestGap::None, TestGap::Missing, TestGap::WeakAssertion];

#[test]
fn pace_specs_hold_across_boundaries() {
    for ceiling in [1, 2, 4, 8] {
        let cfg = LaneConfig::milliseconds(ceiling);
        let mut lane = LaneState::new(ceiling, ceiling);
        assert!(pace_spec::width_in_bounds(&lane, &cfg));

        let mut now = 0u64;
        for step in 0..16u64 {
            let before = lane;
            let epoch = if step % 3 == 0 && before.epoch > 0 {
                before.epoch - 1
            } else {
                before.epoch
            };
            let outcome = lane.on_refusal(&cfg, epoch, ceiling, Some(5_000), now, |s| s / 2);
            assert!(pace_spec::width_in_bounds(&lane, &cfg));
            assert!(pace_spec::hold_is_monotonic(
                before.resume_at,
                lane.resume_at
            ));
            assert!(pace_spec::stale_epoch_preserves_budget(
                &before, &lane, epoch, outcome
            ));
            assert!(pace_spec::give_up_soundness(&before, &cfg, epoch, outcome));
            now = now.saturating_add(1_000);
        }

        for _ in 0..32 {
            let _ = lane.on_accept(&cfg);
            assert!(pace_spec::width_in_bounds(&lane, &cfg));
        }
    }
}

#[test]
fn pace_count_held_and_give_up_boundaries() {
    let cfg = LaneConfig::milliseconds(1);
    let mut lane = LaneState::new(1, 1);

    // Overlapping hold stretches never double-count.
    let before_until = lane.counted_until;
    let before_waited = lane.waited_at_one;
    lane.count_held(100, 1_100);
    assert!(pace_spec::counted_wait_no_double_count(
        before_until,
        before_waited,
        lane.counted_until,
        lane.waited_at_one,
        100,
        1_100,
    ));
    let mid_until = lane.counted_until;
    let mid_waited = lane.waited_at_one;
    lane.count_held(500, 1_100);
    assert!(pace_spec::counted_wait_no_double_count(
        mid_until,
        mid_waited,
        lane.counted_until,
        lane.waited_at_one,
        500,
        1_100,
    ));
    assert_eq!(lane.waited_at_one, 1_000);

    // Give-up threshold on refusal count and on waited_at_one.
    let mut by_count = LaneState::new(1, 1);
    by_count.at_one = GIVE_UP_REFUSALS - 1;
    let before = by_count;
    let out = by_count.on_refusal(&cfg, 0, 1, None, 0, |_| 0);
    assert!(pace_spec::give_up_soundness(&before, &cfg, 0, out));

    let mut by_wait = LaneState::new(1, 1);
    by_wait.waited_at_one = GIVE_UP_WAIT_MS;
    let before = by_wait;
    let out = by_wait.on_refusal(&cfg, 0, 1, None, 0, |_| 0);
    assert!(pace_spec::give_up_soundness(&before, &cfg, 0, out));
}

#[test]
fn cap_severity_specs_hold_exhaustively() {
    let mut harms: Vec<Option<HarmLevel>> = vec![None];
    harms.extend(HarmLevel::ALL.into_iter().map(Some));

    for raw in ALL_SEVERITIES {
        for &harm in &harms {
            for test_strength_only in [false, true] {
                for test_gap in ALL_GAPS {
                    for strict_maint in [false, true] {
                        let capped =
                            cap_severity(raw, harm, test_strength_only, test_gap, strict_maint);
                        assert!(verdict_spec::severity_never_exceeds_harm_ceiling(
                            harm,
                            test_gap,
                            strict_maint,
                            capped
                        ));
                        assert!(
                            verdict_spec::test_strength_only_stays_low_when_not_security_or_data_loss_or_missing(
                                harm,
                                test_strength_only,
                                test_gap,
                                capped
                            )
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn compute_verdict_specs_hold_exhaustively_over_single_findings_and_all_caps() {
    for cap_bits in 0u8..64 {
        let caps = VerdictCaps {
            strict: cap_bits & 1 != 0,
            gate_cap: cap_bits & 2 != 0,
            gap_cap: cap_bits & 4 != 0,
            reduced: cap_bits & 8 != 0,
            incomplete: cap_bits & 16 != 0,
            partial_coverage: cap_bits & 32 != 0,
        };
        let empty: &[FindingVerdict] = &[];
        let v_empty = compute_verdict(empty, caps);
        assert!(verdict_spec::confirmed_high_or_critical_always_blocks(
            empty, v_empty
        ));
        assert!(verdict_spec::incomplete_never_approves(caps, v_empty));
        assert!(verdict_spec::light_or_gate_cap_or_gap_cap_never_approves(
            caps, v_empty
        ));

        for tier in ALL_TIERS {
            for severity in ALL_SEVERITIES {
                for maintainability in [false, true] {
                    let findings = [FindingVerdict {
                        tier,
                        severity,
                        maintainability,
                    }];
                    let v = compute_verdict(&findings, caps);
                    assert!(verdict_spec::confirmed_high_or_critical_always_blocks(
                        &findings, v
                    ));
                    assert!(verdict_spec::incomplete_never_approves(caps, v));
                    assert!(verdict_spec::light_or_gate_cap_or_gap_cap_never_approves(
                        caps, v
                    ));
                }
            }
        }
    }
}

#[test]
fn quorum_spec_holds_exhaustively_up_to_three_votes() {
    assert!(verdict_spec::quorum_never_confirms_without_required_votes(
        &[],
        tier_from_votes(&[])
    ));
    let vote_from_bits = |b: u8| Vote {
        refuted: b & 1 != 0,
        cited_line_matches: b & 2 != 0,
        reachable: b & 4 != 0,
        premise_supported: b & 8 != 0,
    };
    for a in 0u8..16 {
        let v1 = [vote_from_bits(a)];
        assert!(verdict_spec::quorum_never_confirms_without_required_votes(
            &v1,
            tier_from_votes(&v1)
        ));
        for b in 0u8..16 {
            let v2 = [vote_from_bits(a), vote_from_bits(b)];
            assert!(verdict_spec::quorum_never_confirms_without_required_votes(
                &v2,
                tier_from_votes(&v2)
            ));
            for c in 0u8..16 {
                let v3 = [vote_from_bits(a), vote_from_bits(b), vote_from_bits(c)];
                assert!(verdict_spec::quorum_never_confirms_without_required_votes(
                    &v3,
                    tier_from_votes(&v3)
                ));
            }
        }
    }
}
