use craft_kernel::verdict::{HarmLevel, Severity, TestGap, harm_ceiling, hold_test_strength};

use crate::composed::settled_severity;
use crate::specs::harm as spec;

pub(super) const SEVERITIES: [Severity; 5] = [
    Severity::Info,
    Severity::Low,
    Severity::Medium,
    Severity::High,
    Severity::Critical,
];

const GAPS: [TestGap; 3] = [TestGap::None, TestGap::Missing, TestGap::WeakAssertion];

fn harms() -> impl Iterator<Item = Option<HarmLevel>> {
    HarmLevel::ALL.into_iter().map(Some).chain([None])
}

fn holds() -> impl Iterator<Item = spec::Held> {
    (0u8..8).map(|bits| spec::Held {
        test_strength_only: bits & 1 != 0,
        kept_harm: bits & 2 != 0,
        missing: bits & 4 != 0,
    })
}

#[test]
fn every_ceiling_is_the_tables_and_only_two_harms_are_never_held() {
    for harm in harms() {
        for gap in GAPS {
            let top = harm_ceiling(harm, gap);
            assert_eq!(top, spec::expected_ceiling(harm, gap), "{harm:?} {gap:?}");
        }
        if let Some(level) = harm {
            assert_eq!(level.is_never_held(), spec::expected_never_held(level));
        }
    }
}

#[test]
fn every_hold_demotion_and_rank_is_the_one_specified() {
    for from in SEVERITIES {
        assert_eq!(from.worst_first_rank(), spec::expected_rank(from));
        assert_eq!(from.demote(), spec::expected_demotion(from));
        for held in holds() {
            let to =
                hold_test_strength(from, held.test_strength_only, held.kept_harm, held.missing);
            assert!(
                spec::hold_is_exact(from, held, to),
                "{from:?} {held:?} -> {to:?}"
            );
        }
    }
}

#[test]
fn every_settled_severity_is_capped_then_held() {
    for raw in SEVERITIES {
        for harm in harms() {
            for gap in GAPS {
                for (strict, held) in holds().flat_map(|h| [(false, h), (true, h)]) {
                    let to = settled_severity(raw, harm, gap, strict, held);
                    assert!(
                        spec::settled_severity_is_exact(raw, harm, gap, strict, held, to),
                        "{raw:?} {harm:?} {gap:?} strict={strict} {held:?} -> {to:?}"
                    );
                }
            }
        }
    }
}
