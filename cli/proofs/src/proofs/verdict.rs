//! `craft_kernel::verdict`: every run of up to [`FINDINGS`] findings under every combination of caps.

use craft_kernel::verdict::{
    FindingVerdict, Tier, VerdictCaps, compute_verdict, findings_base_verdict,
};

use super::harm::any_severity;
use crate::specs::verdict as spec;

/// The most findings proved; the unwind bound is one past it. A verdict reads each finding once and
/// keeps only the worst, so a fifth brings no case four do not hold.
const FINDINGS: usize = 4;

fn any_finding() -> FindingVerdict {
    FindingVerdict {
        tier: match kani::any::<u8>() {
            0 => Tier::Confirmed,
            1 => Tier::Suspected,
            2 => Tier::Refuted,
            _ => Tier::Unverified,
        },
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

fn any_len() -> usize {
    let len = kani::any();
    kani::assume(len <= FINDINGS);
    len
}

#[kani::proof]
#[kani::unwind(5)]
fn a_runs_verdict_is_the_one_its_table_names() {
    let all: [FindingVerdict; FINDINGS] = std::array::from_fn(|_| any_finding());
    let (findings, caps) = (&all[..any_len()], any_caps());
    assert!(compute_verdict(findings, caps) == spec::expected_verdict(findings, caps));
}

#[kani::proof]
#[kani::unwind(5)]
fn a_runs_verdict_keeps_its_guarantees() {
    let all: [FindingVerdict; FINDINGS] = std::array::from_fn(|_| any_finding());
    let (findings, caps) = (&all[..any_len()], any_caps());
    let verdict = compute_verdict(findings, caps);
    assert!(spec::guarantees_hold(findings, caps, verdict));
}

#[kani::proof]
#[kani::unwind(5)]
fn the_findings_alone_give_the_worst_of_them() {
    let all: [FindingVerdict; FINDINGS] = std::array::from_fn(|_| any_finding());
    let (findings, strict) = (&all[..any_len()], kani::any());
    assert!(findings_base_verdict(findings, strict) == spec::expected_base(findings, strict));
}
