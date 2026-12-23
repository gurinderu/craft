//! `craft_kernel::verdict::quorum`: the majority over every pair of counts, the decision over every
//! panel of up to [`PANEL`] votes.

use craft_kernel::verdict::{Vote, strict_majority, tier_from_votes};

use crate::specs::quorum as spec;

/// The largest panel proved; the unwind bound is one past it. A large change's panel asks three
/// votes.
const PANEL: usize = 5;

fn any_vote() -> Vote {
    Vote {
        refuted: kani::any(),
        cited_line_matches: kani::any(),
        reachable: kani::any(),
        premise_supported: kani::any(),
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn a_panels_decision_is_the_one_its_counts_name() {
    let panel: [Vote; PANEL] = std::array::from_fn(|_| any_vote());
    let len: usize = kani::any();
    kani::assume(len <= PANEL);
    let votes = &panel[..len];
    assert!(tier_from_votes(votes) == spec::expected_decision(votes));
}

#[kani::proof]
fn a_strict_majority_is_more_than_half() {
    let (yes, total) = (kani::any(), kani::any());
    assert!(strict_majority(yes, total) == spec::expected_majority(yes, total));
}
