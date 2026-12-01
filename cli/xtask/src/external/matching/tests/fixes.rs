//! Which "Fixed at" reply bounds coverage: the first one whose commit is on the PR (issue #593).

use std::collections::BTreeMap;

use serde_json::json;

use super::{finding, rec, row, runs, view};
use crate::external::fixtures::sha;
use crate::external::matching::classify;
use crate::external::parse::{Reply, Round};

fn fixed(shas: &[&str]) -> BTreeMap<u64, Vec<Reply>> {
    let replies = shas
        .iter()
        .map(|sha| Reply {
            status: "fixed".into(),
            sha: (*sha).into(),
            at: String::new(),
        })
        .collect();
    BTreeMap::from([(1f64.to_bits(), replies)])
}

/// The bucket and the fix bound of the finding raised at the PR's second commit, over one run at its fourth.
fn classified(shas: &[&str]) -> (String, Option<f64>) {
    let records = [rec(
        "2026-10-04T00-00-00Z",
        3,
        &[row(&json!({ "fp": "other" }))],
        &json!({}),
    )];
    let mut f = finding();
    f.round = Round {
        at: "2026-10-02T00:00:00Z".into(),
        head: Some(sha(2)),
    };
    let c = classify(&f, None, &[], &runs(&records), &view(), &fixed(shas));
    (c.bucket, c.fix_idx)
}

#[test]
fn a_stale_fixed_reply_before_a_current_one_does_not_unbound_coverage() {
    assert_eq!(
        classified(&["abcdef0", "4444444"]),
        ("NOT_SEEN_UNCOVERED".to_owned(), Some(3.0))
    );
}

#[test]
fn a_thread_with_only_stale_fixed_replies_bounds_nothing() {
    assert_eq!(
        classified(&["abcdef0", "fedcba9"]),
        ("NOT_SEEN_COVERED".to_owned(), None)
    );
}
