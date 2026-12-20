//! Formal specification predicates for `craft_kernel::verdict`.

use craft_kernel::verdict::{
    FindingVerdict, HarmLevel, Severity, TestGap, Tier, Verdict, VerdictCaps, Vote, VoteDecision,
    harm_ceiling,
};

/// Any confirmed High or Critical finding guarantees a blocking verdict, regardless of caps.
#[must_use]
pub fn confirmed_high_or_critical_always_blocks(
    findings: &[FindingVerdict],
    verdict: Verdict,
) -> bool {
    let has_blocker = findings.iter().any(|f| {
        f.tier == Tier::Confirmed && matches!(f.severity, Severity::High | Severity::Critical)
    });
    !has_blocker || verdict.is_block()
}

/// An incomplete run (`caps.incomplete`) never produces an approving verdict.
#[must_use]
pub const fn incomplete_never_approves(caps: VerdictCaps, verdict: Verdict) -> bool {
    !caps.incomplete || (!verdict.is_approve() && verdict.is_incomplete())
}

/// A reduced round (light or delta), an unknown gate, or a coverage gap never approves.
#[must_use]
pub const fn light_or_gate_cap_or_gap_cap_never_approves(
    caps: VerdictCaps,
    verdict: Verdict,
) -> bool {
    let capped = caps.reduced || caps.gate_cap || caps.gap_cap;
    !capped || !verdict.is_approve()
}

/// Outside strict maintainability exemption, capped severity never exceeds the harm ceiling.
#[must_use]
pub fn severity_never_exceeds_harm_ceiling(
    harm: Option<HarmLevel>,
    test_gap: TestGap,
    strict_maint: bool,
    capped: Severity,
) -> bool {
    if strict_maint {
        return true;
    }
    match harm_ceiling(harm, test_gap) {
        Some(top) => capped <= top,
        None => true,
    }
}

/// A finding marked test-strength-only stays at or below Low unless it carries security/data-loss
/// harm or is a missing-test gap.
#[must_use]
pub fn test_strength_only_stays_low_when_not_security_or_data_loss_or_missing(
    harm: Option<HarmLevel>,
    test_strength_only: bool,
    test_gap: TestGap,
    capped: Severity,
) -> bool {
    let kept_harm = matches!(harm, Some(HarmLevel::Security | HarmLevel::DataLoss));
    if test_strength_only && !kept_harm && !matches!(test_gap, TestGap::Missing) {
        capped <= Severity::Low
    } else {
        true
    }
}

/// Quorum never confirms a finding without non-empty votes, zero refutations, majority
/// `cited_line_matches`, majority `premise_supported`, and (unless reach-demoted) majority
/// `reachable`.
#[must_use]
pub fn quorum_never_confirms_without_required_votes(
    votes: &[Vote],
    decision: VoteDecision,
) -> bool {
    if decision.tier != Tier::Confirmed {
        return true;
    }
    if votes.is_empty() {
        return false;
    }
    let need = votes.len().div_ceil(2);
    let refutes = votes.iter().filter(|v| v.refuted).count();
    let cited = votes.iter().filter(|v| v.cited_line_matches).count();
    let premises = votes.iter().filter(|v| v.premise_supported).count();
    let reachable = votes.iter().filter(|v| v.reachable).count();
    refutes == 0
        && cited >= need
        && premises >= need
        && !decision.premise_demoted
        && (decision.reach_demoted || reachable >= need)
}
