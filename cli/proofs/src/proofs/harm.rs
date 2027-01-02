//! `craft_kernel::verdict::harm`, over every input: the domains are finite and no harness bounds
//! them.

use craft_kernel::verdict::{HarmLevel, Severity, TestGap, harm_ceiling, hold_test_strength};

use crate::composed::settled_severity;
use crate::specs::harm as spec;

pub(super) fn any_severity() -> Severity {
    match kani::any::<u8>() {
        0 => Severity::Info,
        1 => Severity::Low,
        2 => Severity::Medium,
        3 => Severity::High,
        _ => Severity::Critical,
    }
}

fn any_harm() -> Option<HarmLevel> {
    HarmLevel::ALL.get(usize::from(kani::any::<u8>())).copied()
}

fn any_gap() -> TestGap {
    match kani::any::<u8>() {
        0 => TestGap::None,
        1 => TestGap::Missing,
        _ => TestGap::WeakAssertion,
    }
}

fn any_held() -> spec::Held {
    spec::Held {
        test_strength_only: kani::any(),
        kept_harm: kani::any(),
        missing: kani::any(),
    }
}

#[kani::proof]
fn a_harms_ceiling_is_the_tables() {
    let (harm, gap) = (any_harm(), any_gap());
    assert!(harm_ceiling(harm, gap) == spec::expected_ceiling(harm, gap));
}

#[kani::proof]
fn only_security_and_data_loss_are_never_held() {
    if let Some(harm) = any_harm() {
        assert!(harm.is_never_held() == spec::expected_never_held(harm));
    }
}

#[kani::proof]
fn a_demotion_is_one_step() {
    let from = any_severity();
    assert!(from.demote() == spec::expected_demotion(from));
}

#[kani::proof]
fn a_severity_is_ranked_worst_first() {
    let severity = any_severity();
    assert!(severity.worst_first_rank() == spec::expected_rank(severity));
}

#[kani::proof]
fn the_hold_lowers_test_strength_alone() {
    let (from, held) = (any_severity(), any_held());
    let to = hold_test_strength(from, held.test_strength_only, held.kept_harm, held.missing);
    assert!(spec::hold_is_exact(from, held, to));
}

#[kani::proof]
fn a_settled_severity_is_capped_then_held() {
    let (raw, harm, gap, strict, held) = (
        any_severity(),
        any_harm(),
        any_gap(),
        kani::any(),
        any_held(),
    );
    let settled = settled_severity(raw, harm, gap, strict, held);
    assert!(spec::settled_severity_is_exact(
        raw, harm, gap, strict, held, settled
    ));
}
