use craft_kernel::verdict::{Vote, strict_majority, tier_from_votes};

use crate::specs::quorum as spec;

fn vote(bits: usize) -> Vote {
    Vote {
        refuted: bits & 1 != 0,
        cited_line_matches: bits & 2 != 0,
        reachable: bits & 4 != 0,
        premise_supported: bits & 8 != 0,
    }
}

#[test]
fn every_panel_of_up_to_four_votes_is_decided_by_its_counts() {
    for size in 0..=4u32 {
        for all in 0..16usize.pow(size) {
            let votes: Vec<Vote> = (0..size).map(|i| vote(all >> (4 * i))).collect();
            assert_eq!(
                tier_from_votes(&votes),
                spec::expected_decision(&votes),
                "{votes:?}"
            );
        }
    }
}

#[test]
fn a_strict_majority_is_more_than_half_up_to_the_largest_counts() {
    let edges = [
        0,
        1,
        2,
        3,
        4,
        5,
        usize::MAX / 2,
        usize::MAX / 2 + 1,
        usize::MAX,
    ];
    for yes in edges {
        for total in edges {
            assert_eq!(
                strict_majority(yes, total),
                spec::expected_majority(yes, total),
                "{yes} of {total}"
            );
        }
    }
}
