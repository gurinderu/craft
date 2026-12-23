//! The kernel rules in the order production calls them: a step the proofs run, not a specification.

use craft_kernel::verdict::{HarmLevel, Severity, TestGap, harm_ceiling, hold_test_strength};

use crate::specs::harm::Held;

/// `craft-review`'s `settle::finalize_in`: the harm cap, which strict mode spares a maintainability
/// finding, then the hold — whose two exemptions the review reads from the merged claims as well as
/// from the finding, so they are no function of `harm` and `gap`.
#[must_use]
pub fn settled_severity(
    raw: Severity,
    harm: Option<HarmLevel>,
    gap: TestGap,
    strict_maintainability: bool,
    held: Held,
) -> Severity {
    let capped = match harm_ceiling(harm, gap) {
        Some(top) if !strict_maintainability && raw > top => top,
        _ => raw,
    };
    hold_test_strength(
        capped,
        held.test_strength_only,
        held.kept_harm,
        held.missing,
    )
}
