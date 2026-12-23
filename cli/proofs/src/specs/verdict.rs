//! What `craft_kernel::verdict` must answer for a run's findings and caps.

use craft_kernel::verdict::{BaseVerdict, FindingVerdict, Severity, Tier, Verdict, VerdictCaps};

/// Whether a confirmed finding blocks: Critical or High always, Medium only as a maintainability
/// finding in strict mode.
fn a_finding_blocks(findings: &[FindingVerdict], strict: bool) -> bool {
    findings.iter().any(|f| {
        f.tier == Tier::Confirmed
            && match f.severity {
                Severity::Critical | Severity::High => true,
                Severity::Medium => strict && f.maintainability,
                Severity::Low | Severity::Info => false,
            }
    })
}

fn a_finding_warns(findings: &[FindingVerdict]) -> bool {
    findings
        .iter()
        .any(|f| f.tier == Tier::Confirmed && f.severity == Severity::Medium)
}

/// The verdict the findings alone must give.
#[must_use]
pub fn expected_base(findings: &[FindingVerdict], strict: bool) -> BaseVerdict {
    if a_finding_blocks(findings, strict) {
        BaseVerdict::Block
    } else if a_finding_warns(findings) {
        BaseVerdict::Warning
    } else {
        BaseVerdict::Approve
    }
}

/// The run's verdict, the whole table. An unknown gate holds an Approve at Warning before INCOMPLETE
/// is named; a coverage gap and a reduced round only once nothing is missing.
#[must_use]
pub fn expected_verdict(findings: &[FindingVerdict], caps: VerdictCaps) -> Verdict {
    let block = a_finding_blocks(findings, caps.strict);
    let warn = a_finding_warns(findings) || caps.gate_cap;
    if caps.incomplete {
        return match (block, warn) {
            (true, _) => Verdict::BlockIncomplete,
            (false, true) => Verdict::WarningIncomplete,
            (false, false) => Verdict::Incomplete,
        };
    }
    match (
        block,
        warn || caps.gap_cap || caps.reduced,
        caps.partial_coverage,
    ) {
        (true, _, false) => Verdict::Block,
        (true, _, true) => Verdict::BlockPartialCoverage,
        (false, true, false) => Verdict::Warning,
        (false, true, true) => Verdict::WarningPartialCoverage,
        (false, false, false) => Verdict::Approve,
        (false, false, true) => Verdict::ApprovePartialCoverage,
    }
}

/// Whether `verdict` blocks the change, whatever its suffix.
#[must_use]
pub const fn blocks(verdict: Verdict) -> bool {
    matches!(
        verdict,
        Verdict::Block | Verdict::BlockIncomplete | Verdict::BlockPartialCoverage
    )
}

/// Whether `verdict` approves the change, whatever its suffix.
#[must_use]
pub const fn approves(verdict: Verdict) -> bool {
    matches!(verdict, Verdict::Approve | Verdict::ApprovePartialCoverage)
}

/// The guarantees a reader relies on, each said apart from the table so that a slip in the table
/// does not carry them along: a confirmed Critical or High blocks under any caps, an unfinished run
/// says so, and no cap leaves an approval.
#[must_use]
pub fn guarantees_hold(findings: &[FindingVerdict], caps: VerdictCaps, verdict: Verdict) -> bool {
    let must_block = findings.iter().any(|f| {
        f.tier == Tier::Confirmed && matches!(f.severity, Severity::Critical | Severity::High)
    });
    let says_incomplete = matches!(
        verdict,
        Verdict::Incomplete | Verdict::WarningIncomplete | Verdict::BlockIncomplete
    );
    let capped = caps.incomplete || caps.reduced || caps.gate_cap || caps.gap_cap;
    (!must_block || blocks(verdict))
        && says_incomplete == caps.incomplete
        && !(capped && approves(verdict))
}
