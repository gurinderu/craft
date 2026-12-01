//! The round a finding is attributed to (issue #589): the commenter's own review, an inline-only review with no
//! body, an earlier review-body bullet of the same id, and the earliest of out-of-order duplicate threads.

use serde_json::json;

use super::{Knobs, parsed};
use crate::external::fixtures::{comment, pr, review, sha};
use crate::external::parse::Finding;

fn one(got: &[Finding]) -> &Finding {
    let [f] = got else { panic!("{got:?}") };
    f
}

#[test]
fn an_inline_comments_round_is_its_own_reviewers_review() {
    let view = pr(&[
        review(
            "second's round",
            "2026-10-01T10:01:00Z",
            &json!({ "author": { "login": "second-reviewer" } }),
        ),
        review("ext's round", "2026-10-01T10:05:00Z", &json!({})),
    ]);
    let c = comment(1, "FR-RACE-abc123 must-fix", &json!({}));
    let got = parsed(
        &view,
        &[c],
        &["ext-reviewer", "second-reviewer"],
        true,
        Knobs::default(),
    );
    assert_eq!(one(&got.findings).round.at, "2026-10-01T10:05:00Z");
}

#[test]
fn an_inline_only_review_with_no_body_still_times_its_comments() {
    let view = pr(&[review("", "2026-10-01T10:01:00Z", &json!({}))]);
    let c = comment(1, "FR-RACE-abc123 must-fix", &json!({}));
    for marked in [false, true] {
        let mut c = c.clone();
        if marked {
            c.body.push_str("\n\n<!-- review:request-0a1b2c:1 -->");
        }
        let knobs = Knobs {
            marked,
            ..Knobs::default()
        };
        let got = parsed(&view, &[c], &["ext-reviewer"], true, knobs);
        assert_eq!(
            one(&got.findings).round.at,
            "2026-10-01T10:01:00Z",
            "marked {marked}"
        );
    }
}

#[test]
fn a_body_finding_keeps_its_earlier_round_when_its_id_later_gets_an_inline_anchor() {
    let body = "## Must fix\n- **FR-RACE-abc123** lock dropped `src/a.rs:40`";
    let view = pr(&[
        review(body, "2026-10-01T09:00:00Z", &json!({})),
        review(
            "round two",
            "2026-10-03T10:01:00Z",
            &json!({ "commit": { "oid": sha(2) } }),
        ),
    ]);
    let later = comment(
        7,
        "FR-RACE-abc123 must-fix: still there",
        &json!({ "created_at": "2026-10-03T10:00:00Z", "original_commit_id": sha(2), "line": 44 }),
    );
    let got = parsed(&view, &[later], &["ext-reviewer"], true, Knobs::default());
    let f = one(&got.findings);
    assert_eq!(
        (f.round.at.as_str(), f.round.head.clone(), f.rounds),
        ("2026-10-01T09:00:00Z", Some(sha(1)), 2)
    );
    assert_eq!(
        (f.root_id, f.line),
        (Some(7.0), Some(44.0)),
        "the thread's anchor"
    );
}

#[test]
fn a_body_bullet_and_an_inline_comment_of_one_review_are_one_round() {
    let body = "## Must fix\n- **FR-RACE-abc123** lock dropped";
    let view = pr(&[review(body, "2026-10-01T10:01:00Z", &json!({}))]);
    let c = comment(1, "FR-RACE-abc123 must-fix", &json!({}));
    let got = parsed(&view, &[c], &["ext-reviewer"], true, Knobs::default());
    let f = one(&got.findings);
    assert_eq!((f.rounds, f.root_id), (1, Some(1.0)));
}

#[test]
fn out_of_order_duplicates_read_the_earliest_rounds_thread() {
    let later = comment(
        2,
        "FR-RACE-abc123 optional: again",
        &json!({ "created_at": "2026-10-03T10:00:00Z", "original_commit_id": sha(2), "path": "src/b.rs" }),
    );
    let first = comment(1, "FR-RACE-abc123 must-fix: first", &json!({}));
    let got = parsed(
        &pr(&[]),
        &[later, first],
        &["ext-reviewer"],
        true,
        Knobs::default(),
    );
    let f = one(&got.findings);
    assert_eq!(
        (f.path.as_deref(), f.sev.as_deref(), f.root_id, f.rounds),
        (Some("src/a.rs"), Some("must-fix"), Some(1.0), 2)
    );
    assert_eq!(f.round.at, "2026-10-01T10:00:00Z");
}

#[test]
fn threads_of_one_id_in_the_same_round_read_the_first() {
    let first = comment(1, "FR-RACE-abc123 must-fix: first", &json!({}));
    let second = comment(
        2,
        "FR-RACE-abc123 optional: second",
        &json!({ "path": "src/b.rs" }),
    );
    let got = parsed(
        &pr(&[]),
        &[first, second],
        &["ext-reviewer"],
        true,
        Knobs::default(),
    );
    let f = one(&got.findings);
    assert_eq!(
        (f.path.as_deref(), f.sev.as_deref(), f.root_id, f.rounds),
        (Some("src/a.rs"), Some("must-fix"), Some(1.0), 1)
    );
}

#[test]
fn an_inline_finding_listed_again_under_an_excluded_heading_later_is_still_counted() {
    let view = pr(&[
        review(
            "round one",
            "2026-10-01T10:01:00Z",
            &json!({ "commit": { "oid": sha(1) } }),
        ),
        review(
            "## Seen before\n- **FR-RACE-abc123** · should-fix · verified",
            "2026-10-03T10:01:00Z",
            &json!({ "commit": { "oid": sha(2) } }),
        ),
    ]);
    let c = comment(
        1,
        "FR-RACE-abc123 must-fix: lock dropped",
        &json!({ "created_at": "2026-10-01T10:00:00Z", "original_commit_id": sha(1) }),
    );
    let ex = regex::Regex::new("(?i)pre-existing|question|seen before|not.verified").unwrap();
    let got = parsed(
        &view,
        &[c],
        &["ext-reviewer"],
        true,
        Knobs {
            ex: Some(&ex),
            aside: true,
            ..Knobs::default()
        },
    );
    assert_eq!((got.findings.len(), got.excluded), (1, 0), "{got:?}");
    assert_eq!(one(&got.findings).round.at, "2026-10-01T10:01:00Z");
}
