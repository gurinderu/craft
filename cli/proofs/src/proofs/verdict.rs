//! Kani proof harnesses for `craft_kernel::verdict`.

use craft_kernel::verdict::{
    FindingVerdict, HarmLevel, Severity, TestGap, Tier, VerdictCaps, Vote, cap_severity,
    compute_verdict, tier_from_votes,
};

use crate::specs::verdict as spec;

fn any_severity() -> Severity {
    let tag: u8 = kani::any();
    kani::assume(tag < 5);
    match tag {
        0 => Severity::Info,
        1 => Severity::Low,
        2 => Severity::Medium,
        3 => Severity::High,
        _ => Severity::Critical,
    }
}

fn any_harm_level() -> Option<HarmLevel> {
    let tag: u8 = kani::any();
    kani::assume(tag <= 10);
    if tag == 10 {
        None
    } else {
        Some(HarmLevel::ALL[usize::from(tag)])
    }
}

fn any_tier() -> Tier {
    let tag: u8 = kani::any();
    kani::assume(tag < 4);
    match tag {
        0 => Tier::Confirmed,
        1 => Tier::Suspected,
        2 => Tier::Refuted,
        _ => Tier::Unverified,
    }
}

fn any_test_gap() -> TestGap {
    let tag: u8 = kani::any();
    kani::assume(tag < 3);
    match tag {
        0 => TestGap::None,
        1 => TestGap::Missing,
        _ => TestGap::WeakAssertion,
    }
}

fn any_finding() -> FindingVerdict {
    FindingVerdict {
        tier: any_tier(),
        severity: any_severity(),
        maintainability: kani::any(),
    }
}

fn any_caps() -> VerdictCaps {
    VerdictCaps {
        strict: kani::any(),
        gate_cap: kani::any(),
        gap_cap: kani::any(),
        reduced: kani::any(),
        incomplete: kani::any(),
        partial_coverage: kani::any(),
    }
}

fn any_vote() -> Vote {
    Vote {
        refuted: kani::any(),
        cited_line_matches: kani::any(),
        reachable: kani::any(),
        premise_supported: kani::any(),
    }
}

#[kani::proof]
fn prove_confirmed_high_or_critical_always_blocks() {
    let len: usize = kani::any();
    kani::assume(len <= 4);
    let buf = [any_finding(), any_finding(), any_finding(), any_finding()];
    let findings = &buf[..len];
    let caps = any_caps();

    let verdict = compute_verdict(findings, caps);
    assert!(spec::confirmed_high_or_critical_always_blocks(
        findings, verdict
    ));
}

#[kani::proof]
fn prove_incomplete_never_approves() {
    let len: usize = kani::any();
    kani::assume(len <= 4);
    let buf = [any_finding(), any_finding(), any_finding(), any_finding()];
    let findings = &buf[..len];
    let caps = any_caps();

    let verdict = compute_verdict(findings, caps);
    assert!(spec::incomplete_never_approves(caps, verdict));
}

#[kani::proof]
fn prove_caps_never_approve() {
    let len: usize = kani::any();
    kani::assume(len <= 4);
    let buf = [any_finding(), any_finding(), any_finding(), any_finding()];
    let findings = &buf[..len];
    let caps = any_caps();

    let verdict = compute_verdict(findings, caps);
    assert!(spec::light_or_gate_cap_or_gap_cap_never_approves(
        caps, verdict
    ));
}

#[kani::proof]
fn prove_severity_never_exceeds_harm_ceiling() {
    let raw = any_severity();
    let harm = any_harm_level();
    let test_strength_only: bool = kani::any();
    let test_gap = any_test_gap();
    let strict_maint: bool = kani::any();

    let capped = cap_severity(raw, harm, test_strength_only, test_gap, strict_maint);
    assert!(spec::severity_never_exceeds_harm_ceiling(
        harm,
        test_gap,
        strict_maint,
        capped
    ));
}

#[kani::proof]
fn prove_test_strength_only_stays_low() {
    let raw = any_severity();
    let harm = any_harm_level();
    let test_strength_only: bool = kani::any();
    let test_gap = any_test_gap();
    let strict_maint: bool = kani::any();

    let capped = cap_severity(raw, harm, test_strength_only, test_gap, strict_maint);
    assert!(
        spec::test_strength_only_stays_low_when_not_security_or_data_loss_or_missing(
            harm,
            test_strength_only,
            test_gap,
            capped
        )
    );
}

#[kani::proof]
fn prove_quorum_never_confirms_without_required_votes() {
    let len: usize = kani::any();
    kani::assume(len <= 5);
    let buf = [any_vote(), any_vote(), any_vote(), any_vote(), any_vote()];
    let votes = &buf[..len];

    let decision = tier_from_votes(votes);
    assert!(spec::quorum_never_confirms_without_required_votes(
        votes, decision
    ));
}
