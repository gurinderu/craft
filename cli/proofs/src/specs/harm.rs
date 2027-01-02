//! What `craft_kernel::verdict::harm` must answer (realm `@nick/craft`, nodes #379, #527, #895,
//! #986, #1047).

use craft_kernel::verdict::{HarmLevel, Severity, TestGap};

/// The ceiling table, every harm level against every test gap.
#[must_use]
pub const fn expected_ceiling(harm: Option<HarmLevel>, gap: TestGap) -> Option<Severity> {
    match (harm, gap) {
        (None, TestGap::None | TestGap::Missing) => None,
        (
            Some(
                HarmLevel::DataLoss
                | HarmLevel::Security
                | HarmLevel::Outage
                | HarmLevel::Irreversible
                | HarmLevel::RepoRule,
            ),
            TestGap::None | TestGap::Missing,
        )
        | (Some(HarmLevel::IntentUnmet), TestGap::None) => Some(Severity::Critical),
        (
            None
            | Some(
                HarmLevel::DataLoss
                | HarmLevel::Security
                | HarmLevel::Outage
                | HarmLevel::Irreversible
                | HarmLevel::IntentUnmet
                | HarmLevel::RepoRule,
            ),
            TestGap::WeakAssertion,
        )
        | (Some(HarmLevel::IntentUnmet), TestGap::Missing)
        | (Some(HarmLevel::OperatorRecovery), _) => Some(Severity::Medium),
        (Some(HarmLevel::SelfHealing | HarmLevel::Text | HarmLevel::None), _) => {
            Some(Severity::Low)
        }
    }
}

/// Only a security or data-loss harm is never held at Low.
#[must_use]
pub const fn expected_never_held(harm: HarmLevel) -> bool {
    matches!(harm, HarmLevel::Security | HarmLevel::DataLoss)
}

/// One step down, Info the floor.
#[must_use]
pub const fn expected_demotion(from: Severity) -> Severity {
    match from {
        Severity::Critical => Severity::High,
        Severity::High => Severity::Medium,
        Severity::Medium => Severity::Low,
        Severity::Low | Severity::Info => Severity::Info,
    }
}

/// Worst first, so that the larger rank is the less severe.
#[must_use]
pub const fn expected_rank(severity: Severity) -> usize {
    match severity {
        Severity::Critical => 0,
        Severity::High => 1,
        Severity::Medium => 2,
        Severity::Low => 3,
        Severity::Info => 4,
    }
}

/// What the test-strength hold reads of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// Its verifiers judged it test strength at correct code.
    pub test_strength_only: bool,
    /// It, or a claim merged into it, names a security or data-loss harm.
    pub kept_harm: bool,
    /// It, or a finding merged into it, is a missing test.
    pub missing: bool,
}

/// A test-strength finding is held at Low, never raised; every other keeps its severity, the
/// security, data-loss and missing-test ones among them.
#[must_use]
pub fn hold_is_exact(from: Severity, held: Held, to: Severity) -> bool {
    if held.test_strength_only && !held.kept_harm && !held.missing && from > Severity::Low {
        to == Severity::Low
    } else {
        to == from
    }
}

/// The severity a settled finding leaves with: at most its table ceiling, unless strict mode spares
/// it as a maintainability finding, and then the hold.
#[must_use]
pub fn settled_severity_is_exact(
    raw: Severity,
    harm: Option<HarmLevel>,
    gap: TestGap,
    strict_maintainability: bool,
    held: Held,
    settled: Severity,
) -> bool {
    let capped = match expected_ceiling(harm, gap) {
        Some(top) if !strict_maintainability && raw > top => top,
        _ => raw,
    };
    hold_is_exact(capped, held, settled)
}
