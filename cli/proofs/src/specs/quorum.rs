//! What `craft_kernel::verdict::quorum` must answer (realm `@nick/craft`, nodes #379, #407).

use craft_kernel::verdict::{Tier, Vote, VoteDecision};

/// The panel's whole decision, both ways: the tier it must reach and the demotions it must and must
/// not name.
#[must_use]
pub fn expected_decision(votes: &[Vote]) -> VoteDecision {
    let twice = |says: fn(&Vote) -> bool| 2 * votes.iter().filter(|v| says(v)).count();
    let n = votes.len();
    let (tier, premise_demoted, reach_demoted) = if n == 0 {
        (Tier::Unverified, false, false)
    } else if twice(|v| v.cited_line_matches) < n || twice(|v| v.refuted) > n {
        (Tier::Refuted, false, false)
    } else if votes.iter().any(|v| v.refuted) {
        (Tier::Suspected, false, false)
    } else if twice(|v| v.premise_supported) < n {
        (Tier::Suspected, true, false)
    } else {
        (Tier::Confirmed, false, twice(|v| v.reachable) < n)
    };
    VoteDecision {
        tier,
        premise_demoted,
        reach_demoted,
    }
}

/// More than half, counted wide enough that nothing overflows.
#[must_use]
pub const fn expected_majority(yes: usize, total: usize) -> bool {
    2 * (yes as u128) > total as u128
}
