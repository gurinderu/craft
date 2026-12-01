use std::collections::{BTreeMap, BTreeSet};

use craft_store::js::Obj;
use regex::Regex;
use serde_json::json;

use super::{Input, PrMatch, craft_only, match_pr, tally, unmatched_decisions};
use crate::external::fixtures::{comment_json, obj, patterns, sha, strings};
use crate::external::matching::tests::{rec, row, runs, view};
use crate::external::parse::Options;

#[test]
fn the_precision_side_is_confirmed_medium_plus_rows_no_finding_matched_once_per_file_and_fingerprint()
 {
    let records = [
        rec(
            "2026-10-01T00-00-00Z",
            1,
            &[
                row(&json!({})),
                row(&json!({ "fp": "m", "severity": "Medium" })),
                row(&json!({ "fp": "l", "severity": "Low" })),
                row(&json!({ "fp": "s", "tier": "suspected" })),
            ],
            &json!({}),
        ),
        rec(
            "2026-10-02T00-00-00Z",
            2,
            &[
                row(&json!({ "fp": "m", "severity": "Medium" })),
                row(&json!({ "fp": "m", "file": "src/b.rs", "severity": "Medium" })),
            ],
            &json!({}),
        ),
    ];
    let got = craft_only(&runs(&records), &BTreeSet::from(["fp000001".to_owned()]));
    let read: Vec<_> = got
        .iter()
        .map(|c| (c.file.as_str(), c.fp.as_str(), c.first_run.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            ("src/a.rs", "m", "2026-10-01T00-00-00Z"),
            ("src/b.rs", "m", "2026-10-02T00-00-00Z"),
        ]
    );
}

/// One PR matched with the options given, over the records, with decisions written as JSON or none.
fn matched(
    n: u64,
    comments: &[serde_json::Value],
    records: &[Obj],
    o: &Options<'_>,
    decisions: Option<&serde_json::Value>,
) -> PrMatch {
    let comments: Vec<_> = comments
        .iter()
        .map(|c| crate::external::github::Comment::read(&obj(c)))
        .collect();
    let decisions = decisions.map(obj);
    let projects = strings(&["/work/repo"]);
    let input = Input {
        repo: "example/repo",
        pr: &view(),
        comments: &comments,
        records,
        projects: &projects,
        options: o,
        decisions: decisions.as_ref(),
        n,
        top: 4,
    };
    match_pr(&patterns(), &input)
}

#[test]
fn one_pr_without_decisions_has_candidates_only_and_with_them_buckets_and_the_precision_side() {
    let p = patterns();
    let c = crate::external::fixtures::comment_json(
        1,
        "FR-RACE-abc123 must-fix lock guard dropped",
        &json!({ "line": 41, "original_commit_id": sha(3), "created_at": "2026-10-02T12:00:00Z", "html_url": null }),
    );
    let records = [rec(
        "2026-10-01T00-00-00Z",
        2,
        &[
            row(&json!({})),
            row(&json!({ "fp": "extra", "line": 300, "severity": "Medium" })),
        ],
        &json!({}),
    )];
    let (id, reviewers) = (
        Regex::new("FR-[A-Z]+-[0-9a-f]{6}").unwrap(),
        strings(&["ext-reviewer"]),
    );
    let o = Options {
        reviewers: &reviewers,
        id_re: Some(&id),
        ex_re: None,
        sev_re: &p.default_severity,
        marked_sev_re: &p.default_severity,
        marked: &[],
        aside_pre_existing: false,
    };
    let bare = matched(7, std::slice::from_ref(&c), &records, &o, None);
    assert_eq!(bare.results[0].bucket(), None);
    assert_eq!(
        bare.results[0]
            .cands
            .iter()
            .map(|c| c.fp.as_str())
            .collect::<Vec<_>>(),
        ["fp000001"]
    );
    assert!(bare.craft_only.is_none());
    let d =
        json!({ "7:FR-RACE-abc123": { "matches": [{ "rec": "2026-10-01", "fp": "fp000001" }] } });
    let decided = matched(7, &[c], &records, &o, Some(&d));
    assert_eq!(decided.results[0].bucket(), Some("SEEN_CONFIRMED"));
    let only: Vec<&str> = decided
        .craft_only
        .as_ref()
        .unwrap()
        .iter()
        .map(|c| c.fp.as_str())
        .collect();
    assert_eq!(only, ["extra"]);
    let prs = BTreeMap::from([(7, decided)]);
    assert_eq!(
        tally(&prs),
        [
            ("7|must-fix|SEEN_CONFIRMED".to_owned(), 1),
            ("ALL|must-fix|SEEN_CONFIRMED".to_owned(), 1)
        ]
    );
}

#[test]
fn tally_counts_findings_within_each_pr_and_across_prs() {
    let p = patterns();
    let reviewers = strings(&["ext-reviewer"]);
    let o = Options {
        reviewers: &reviewers,
        id_re: None,
        ex_re: None,
        sev_re: &p.default_severity,
        marked_sev_re: &p.default_severity,
        marked: &[],
        aside_pre_existing: false,
    };
    let comment = |id| comment_json(id, "must-fix lock guard dropped", &json!({}));
    let decisions = json!({});
    let prs = BTreeMap::from([
        (
            7,
            matched(7, &[comment(1), comment(2)], &[], &o, Some(&decisions)),
        ),
        (8, matched(8, &[comment(3)], &[], &o, Some(&decisions))),
    ]);
    assert_eq!(
        tally(&prs),
        [
            ("7|must-fix|NOT_SEEN_UNCOVERED".to_owned(), 2),
            ("8|must-fix|NOT_SEEN_UNCOVERED".to_owned(), 1),
            ("ALL|must-fix|NOT_SEEN_UNCOVERED".to_owned(), 3),
        ]
    );
}

#[test]
fn tally_keeps_equivalent_labels_distinct_and_in_first_seen_order_per_pr_and_overall() {
    let reviewers = strings(&["ext-reviewer"]);
    let severity = Regex::new(r"^(\S+)").unwrap();
    let o = Options {
        reviewers: &reviewers,
        id_re: None,
        ex_re: None,
        sev_re: &severity,
        marked_sev_re: &severity,
        marked: &[],
        aside_pre_existing: false,
    };
    let decisions = json!({});
    let comment = |id, label| comment_json(id, label, &json!({}));
    for [first, second] in [["é", "e\u{301}"], ["e\u{301}", "é"]] {
        let prs = BTreeMap::from([
            (
                7,
                matched(
                    7,
                    &[comment(1, first), comment(2, second), comment(3, first)],
                    &[],
                    &o,
                    Some(&decisions),
                ),
            ),
            (
                8,
                matched(
                    8,
                    &[comment(4, second), comment(5, first)],
                    &[],
                    &o,
                    Some(&decisions),
                ),
            ),
        ]);
        assert_eq!(
            tally(&prs),
            [
                (format!("7|{first}|NOT_SEEN_UNCOVERED"), 2),
                (format!("7|{second}|NOT_SEEN_UNCOVERED"), 1),
                (format!("8|{second}|NOT_SEEN_UNCOVERED"), 1),
                (format!("8|{first}|NOT_SEEN_UNCOVERED"), 1),
                (format!("ALL|{first}|NOT_SEEN_UNCOVERED"), 3),
                (format!("ALL|{second}|NOT_SEEN_UNCOVERED"), 2),
            ],
            "first label: {first:?}"
        );
    }
}

#[test]
fn decision_keys_no_matched_finding_carries_are_named() {
    let p = patterns();
    let reviewers = strings(&["ext-reviewer"]);
    let o = Options {
        reviewers: &reviewers,
        id_re: None,
        ex_re: None,
        sev_re: &p.default_severity,
        marked_sev_re: &p.default_severity,
        marked: &[],
        aside_pre_existing: false,
    };
    let c = crate::external::fixtures::comment_json(1, "x", &json!({}));
    let prs = BTreeMap::from([(7, matched(7, &[c], &[], &o, Some(&json!({}))))]);
    let decisions = obj(&json!({ "7:r1": {}, "7:b": {}, "8:r1": {} }));
    assert_eq!(unmatched_decisions(&decisions, &prs), ["7:b", "8:r1"]);
}

#[test]
fn a_pr_in_fluence_reviews_format_shows_the_severity_as_written_beside_its_tier() {
    let p = patterns();
    let at = json!({ "user": { "login": "pr-author" }, "line": 41, "original_commit_id": sha(3), "created_at": "2026-10-02T12:00:00Z" });
    let comments = [
        crate::external::fixtures::comment_json(
            1,
            "Important: lock guard dropped\n\n<!-- review:request-0a1b2c:1 -->",
            &at,
        ),
        crate::external::fixtures::comment_json(2, "Nit: my own note", &at),
    ];
    let reviewers = strings(&["pr-author"]);
    let o = Options {
        reviewers: &reviewers,
        id_re: None,
        ex_re: None,
        sev_re: &p.fluence_severity,
        marked_sev_re: &p.fluence_severity,
        marked: &reviewers,
        aside_pre_existing: false,
    };
    let got = matched(7, &comments, &[], &o, Some(&json!({})));
    assert_eq!(got.marked, reviewers);
    let read: Vec<_> = got
        .results
        .iter()
        .map(|r| {
            (
                r.finding.id.as_str(),
                r.finding.sev.as_deref(),
                r.finding.tier.as_deref(),
            )
        })
        .collect();
    assert_eq!(read, [("r1", Some("important"), Some("should-fix"))]);
    let prs = BTreeMap::from([(7, got)]);
    assert_eq!(
        tally(&prs),
        [
            ("7|important(should-fix)|NOT_SEEN_UNCOVERED".to_owned(), 1),
            ("ALL|important(should-fix)|NOT_SEEN_UNCOVERED".to_owned(), 1)
        ]
    );
}
