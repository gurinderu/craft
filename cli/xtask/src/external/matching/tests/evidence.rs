use std::collections::BTreeMap;

use serde_json::json;

use super::{Reply, bucket, classify, finding, rec, row, runs, sha, view};

#[test]
fn still_present_makes_a_later_run_on_that_commit_strong() {
    let f = finding(); // Filed at sha(3).
    let pr = view();
    let runs = runs(&[rec("2026-10-03T00-00-00Z", 3, &[], &json!({}))]);
    let mut replies = BTreeMap::new();
    let without = classify(&f, None, &[], &runs, &pr, &replies);
    assert_eq!(without.covered_at_head.len(), 1);
    assert_eq!(without.covered_strong, 0);

    replies.insert(
        f.root_id.unwrap().to_bits(),
        vec![Reply {
            status: "still present".into(),
            sha: sha(4),
            at: "2026-10-03T12:00:00Z".into(),
        }],
    );
    let with = classify(&f, None, &[], &runs, &pr, &replies);
    assert_eq!(with.covered_at_head, without.covered_at_head);
    assert_eq!(with.covered_strong, 1);
}

#[test]
fn confirmed_before_round_match_wins_over_weak_in_either_order() {
    let records = [rec(
        "2026-10-01T00-00-00Z",
        2,
        &[
            row(&json!({ "fp": "weak", "tier": "suspected" })),
            row(&json!({ "fp": "confirmed" })),
        ],
        &json!({}),
    )];
    for [first, second] in [["weak", "confirmed"], ["confirmed", "weak"]] {
        let decision = json!({ "matches": [
            { "rec": "2026-10-01", "fp": first },
            { "rec": "2026-10-01", "fp": second }
        ] });
        assert_eq!(
            bucket(&records, &decision),
            "SEEN_CONFIRMED",
            "{first} first"
        );
    }
}
