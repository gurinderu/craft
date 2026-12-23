//! Pure verifier panel quorum arithmetic (realm `@nick/craft`, nodes #379, #407).

use super::Tier;

/// The four boolean judgements of one shaped verifier vote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Vote {
    pub refuted: bool,
    pub cited_line_matches: bool,
    pub reachable: bool,
    pub premise_supported: bool,
}

/// Quorum decision for a panel of shaped votes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VoteDecision {
    pub tier: Tier,
    /// True when a confirmed finding was demoted to `Suspected` because its off-site premise
    /// lacked majority support.
    pub premise_demoted: bool,
    /// True when a confirmed finding lacked majority production reachability and its severity
    /// must be demoted by one step.
    pub reach_demoted: bool,
}

/// Whether `yes` forms a strict majority of `total` (`yes * 2 > total`, overflow-safe).
#[must_use]
pub const fn strict_majority(yes: usize, total: usize) -> bool {
    yes > total / 2
}

/// Whether `count` reaches at least half of `total` rounded up (`count >= ceil(total / 2)`).
#[must_use]
const fn held_majority(count: usize, total: usize) -> bool {
    count >= total.div_ceil(2)
}

/// Pure verifier panel quorum matching `craft-review`'s `settle::decide`:
/// - Empty panel -> `Unverified`.
/// - Fewer than `ceil(n/2)` `cited_line_matches` or a strict majority of `refuted` -> `Refuted`.
/// - Zero `refuted` -> `Confirmed`, subject to premise demotion (`Suspected`) and reach demotion.
/// - Otherwise (some `refuted`, not a strict majority) -> `Suspected`.
#[must_use]
pub fn tier_from_votes(votes: &[Vote]) -> VoteDecision {
    let n = votes.len();
    if n == 0 {
        return VoteDecision {
            tier: Tier::Unverified,
            premise_demoted: false,
            reach_demoted: false,
        };
    }
    let mut refutes: usize = 0;
    let mut cited: usize = 0;
    let mut premises: usize = 0;
    let mut reachable: usize = 0;
    for v in votes {
        refutes += usize::from(v.refuted);
        cited += usize::from(v.cited_line_matches);
        premises += usize::from(v.premise_supported);
        reachable += usize::from(v.reachable);
    }
    if !held_majority(cited, n) || strict_majority(refutes, n) {
        return VoteDecision {
            tier: Tier::Refuted,
            premise_demoted: false,
            reach_demoted: false,
        };
    }
    if refutes > 0 {
        return VoteDecision {
            tier: Tier::Suspected,
            premise_demoted: false,
            reach_demoted: false,
        };
    }
    if !held_majority(premises, n) {
        return VoteDecision {
            tier: Tier::Suspected,
            premise_demoted: true,
            reach_demoted: false,
        };
    }
    VoteDecision {
        tier: Tier::Confirmed,
        premise_demoted: false,
        reach_demoted: !held_majority(reachable, n),
    }
}
