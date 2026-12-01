use std::collections::BTreeMap;

use craft_store::js::{Js, Obj};
use serde_json::{Value, json};

use super::{WINDOW, anchors, classify, rank_candidates};
use crate::external::fixtures::{merged, obj, patterns, sha};
use crate::external::github::PrView;
use crate::external::parse::{Finding, Reply, Round};
use crate::external::runs::{Run, branch_runs};

mod evidence;
mod fixes;

pub fn view() -> PrView {
    PrView {
        head_ref: "feat/x".into(),
        commits: (1..=5).map(sha).collect(),
        ..PrView::default()
    }
}

pub fn row(over: &Value) -> Value {
    let base = json!({
        "fp": "fp000001", "file": "src/a.rs", "line": 40, "symbol": "", "severity": "High", "tier": "confirmed",
        "disposition": "open", "title": "lock dropped before write", "why": "the guard goes out of scope",
    });
    merged(base, over)
}

/// A review run at commit `head` (an index into the PR's commits).
pub fn rec(ts: &str, head: u32, ledger: &[Value], over: &Value) -> Obj {
    let base = json!({
        "name": "review", "ts": ts, "project": "/work/repo", "branch": "feat/x", "head": sha(head + 1),
        "ledger": ledger, "uncoveredFiles": [], "verdict": "Warning",
    });
    obj(&merged(base, over))
}

pub fn finding() -> Finding {
    Finding {
        id: "FR-RACE-abc123".into(),
        path: Some("src/a.rs".into()),
        line: Some(40.0),
        sev: Some("must-fix".into()),
        tier: None,
        body: "FR-RACE-abc123 must-fix: the lock guard dropped before the write".into(),
        ctx: String::new(),
        url: None,
        root_id: Some(1.0),
        round: Round {
            at: "2026-10-02T12:00:00Z".into(),
            head: Some(sha(3)),
        },
        rounds: 1,
    }
}

pub fn runs(records: &[Obj]) -> Vec<Run> {
    branch_runs(records, &view(), &["/work/repo".to_owned()], true)
}

/// The bucket of `f` under a decision written as JSON, over the records, with the reviewer's replies.
fn bucket_of(
    records: &[Obj],
    d: &Value,
    f: &Finding,
    replies: &BTreeMap<u64, Vec<Reply>>,
) -> String {
    let d = obj(d);
    let matches = d.get("matches").and_then(Js::as_arr).unwrap_or_default();
    let bucket = d.get("bucket").and_then(Js::as_str);
    classify(f, bucket, matches, &runs(records), &view(), replies).bucket
}

fn bucket(records: &[Obj], d: &Value) -> String {
    bucket_of(records, d, &finding(), &BTreeMap::new())
}

fn matched(fp: &str) -> Value {
    json!({ "matches": [{ "rec": "2026-10-01", "fp": fp }] })
}

#[test]
fn anchors_are_the_findings_own_line_and_every_range_its_body_cites() {
    let mut f = finding();
    f.body = "see `src/b.rs:10-12` and `src/c.rs:5`".into();
    let got: Vec<(String, f64, f64)> = anchors(&patterns(), &f)
        .into_iter()
        .map(|a| (a.file, a.lo, a.hi))
        .collect();
    assert_eq!(
        got,
        [
            ("src/b.rs".into(), 10.0, 12.0),
            ("src/c.rs".into(), 5.0, 5.0),
            ("src/a.rs".into(), 40.0, 40.0)
        ]
    );
}

#[test]
fn candidates_are_the_same_file_within_the_window_a_cited_range_or_a_named_symbol_ranked_by_overlap()
 {
    let ledger = [
        row(&json!({ "fp": "in", "line": 40.0 + WINDOW })),
        row(&json!({ "fp": "out", "line": 40.0 + WINDOW + 1.0 })),
        row(&json!({ "fp": "otherfile", "file": "src/z.rs" })),
        row(&json!({ "fp": "sym", "line": 400, "symbol": "flush_all", "title": "unrelated" })),
        row(&json!({ "fp": "cited", "file": "src/b.rs", "line": 30, "title": "x" })),
    ];
    let records = [
        rec("2026-10-01T00-00-00Z", 2, &ledger, &json!({})),
        rec(
            "2026-10-03T00-00-00Z",
            3,
            &[row(&json!({ "fp": "late" }))],
            &json!({}),
        ),
    ];
    let mut f = finding();
    f.body =
        "FR-RACE-abc123 the lock guard dropped before the write in flush_all; see `src/b.rs:20`"
            .into();
    let c = rank_candidates(&patterns(), &f, &runs(&records));
    let mut fps: Vec<&str> = c.iter().map(|x| x.fp.as_str()).collect();
    fps.sort_unstable();
    assert_eq!(fps, ["cited", "in", "late", "sym"]);
    assert!(c[0].score > c[c.len() - 1].score, "best overlap first");
    // As the JavaScript matcher ranked them, scores and order alike.
    let read: Vec<(&str, f64)> = c.iter().map(|x| (x.fp.as_str(), x.score)).collect();
    assert_eq!(
        read,
        [("in", 0.5), ("late", 0.5), ("cited", 0.1), ("sym", 0.091)]
    );
    let after: Vec<&str> = c
        .iter()
        .filter(|x| !x.before)
        .map(|x| x.fp.as_str())
        .collect();
    assert_eq!(after, ["late"], "filed after the reviewer's round");
}

#[test]
fn seen_before_the_reviewers_round_is_confirmed_within_one_rank_of_theirs_else_weak() {
    let records = [rec(
        "2026-10-01T00-00-00Z",
        2,
        &[
            row(&json!({})),
            row(&json!({ "fp": "low", "severity": "Low" })),
            row(&json!({ "fp": "sus", "tier": "suspected" })),
        ],
        &json!({}),
    )];
    assert_eq!(bucket(&records, &matched("fp000001")), "SEEN_CONFIRMED");
    assert_eq!(
        bucket(&records, &matched("low")),
        "SEEN_WEAK",
        "Low against must-fix"
    );
    assert_eq!(
        bucket(&records, &matched("sus")),
        "SEEN_WEAK",
        "not confirmed"
    );
    let mut optional = finding();
    optional.sev = Some("optional".into());
    assert_eq!(
        bucket_of(&records, &matched("low"), &optional, &BTreeMap::new()),
        "SEEN_CONFIRMED"
    );
}

#[test]
fn seen_only_after_the_round_is_later_and_a_match_naming_no_such_row_does_not_count() {
    let records = [rec(
        "2026-10-05T00-00-00Z",
        4,
        &[row(&json!({}))],
        &json!({}),
    )];
    let later = json!({ "matches": [{ "rec": "2026-10-05", "fp": "fp000001" }] });
    assert_eq!(bucket(&records, &later), "SEEN_LATER");
    let nope = json!({ "matches": [{ "rec": "2026-10-05", "fp": "nope" }] });
    assert_eq!(bucket(&records, &nope), "NOT_SEEN_COVERED");
}

#[test]
fn not_seen_is_covered_at_the_reviewers_head_uncovered_or_unclear() {
    let at = |head, over: Value| [rec("2026-10-03T00-00-00Z", head, &[row(&json!({}))], &over)];
    assert_eq!(bucket(&at(2, json!({})), &json!({})), "NOT_SEEN_COVERED");
    assert_eq!(
        bucket(
            &at(2, json!({ "uncoveredFiles": ["src/a.rs"] })),
            &json!({})
        ),
        "NOT_SEEN_UNCOVERED"
    );
    let earlier = [rec(
        "2026-10-01T00-00-00Z",
        1,
        &[row(&json!({ "fp": "other" }))],
        &json!({}),
    )];
    assert_eq!(bucket(&earlier, &json!({})), "UNCLEAR");
    assert_eq!(
        bucket(&at(2, json!({ "path": "src/other" })), &json!({})),
        "NOT_SEEN_UNCOVERED",
        "outside the run's path"
    );
    assert_eq!(
        bucket(&at(2, json!({ "path": "src" })), &json!({})),
        "NOT_SEEN_COVERED",
        "inside it"
    );
}

#[test]
fn a_complete_run_with_an_empty_ledger_covers_and_a_dead_run_alone_leaves_it_unclear() {
    assert_eq!(
        bucket(
            &[rec("2026-10-03T00-00-00Z", 2, &[], &json!({}))],
            &json!({})
        ),
        "NOT_SEEN_COVERED"
    );
    for dead in [
        json!({ "partial": true }),
        json!({ "verdict": "INCOMPLETE" }),
        json!({ "notRun": ["safety lens never returned"] }),
    ] {
        assert_eq!(
            bucket(
                &[rec("2026-10-03T00-00-00Z", 2, &[row(&json!({}))], &dead)],
                &json!({})
            ),
            "UNCLEAR",
            "{dead}"
        );
    }
    let beside = [
        rec("2026-10-03T00-00-00Z", 2, &[], &json!({ "partial": true })),
        rec("2026-10-04T00-00-00Z", 3, &[], &json!({})),
    ];
    assert_eq!(
        bucket(&beside, &json!({})),
        "NOT_SEEN_COVERED",
        "a complete run beside it"
    );
}

#[test]
fn runs_only_after_the_reviewers_own_fixed_at_leave_it_uncovered_and_a_fix_off_the_pr_bounds_nothing()
 {
    let records = [rec(
        "2026-10-04T00-00-00Z",
        3,
        &[row(&json!({ "fp": "other" }))],
        &json!({}),
    )];
    let fixed_at = |sha: &str| {
        BTreeMap::from([(
            1f64.to_bits(),
            vec![Reply {
                status: "fixed".into(),
                sha: sha.into(),
                at: String::new(),
            }],
        )])
    };
    let mut f = finding();
    f.round = Round {
        at: "2026-10-02T00:00:00Z".into(),
        head: Some(sha(2)),
    };
    assert_eq!(
        bucket_of(&records, &json!({}), &f, &fixed_at("4444444")),
        "NOT_SEEN_UNCOVERED"
    );
    assert_eq!(
        bucket_of(&records, &json!({}), &f, &fixed_at("abcdef0")),
        "NOT_SEEN_COVERED"
    );
}

#[test]
fn a_delta_run_covers_nothing_yet_a_row_it_filed_still_proves_the_finding_seen() {
    let delta = json!({ "lensScope": "delta" });
    assert_eq!(
        bucket(
            &[rec(
                "2026-10-03T00-00-00Z",
                2,
                &[row(&json!({ "fp": "other" }))],
                &delta
            )],
            &json!({})
        ),
        "UNCLEAR"
    );
    assert_eq!(
        bucket(
            &[rec("2026-10-01T00-00-00Z", 2, &[row(&json!({}))], &delta)],
            &matched("fp000001")
        ),
        "SEEN_CONFIRMED"
    );
    let both = [
        rec("2026-10-03T00-00-00Z", 2, &[], &delta),
        rec(
            "2026-10-03T00-00-01Z",
            2,
            &[],
            &json!({ "lensScope": "full" }),
        ),
    ];
    assert_eq!(bucket(&both, &json!({})), "NOT_SEEN_COVERED");
}

#[test]
fn a_decided_bucket_overrides_the_computed_one() {
    assert_eq!(
        bucket(&[], &json!({ "bucket": "UNCLEAR", "matches": [] })),
        "UNCLEAR"
    );
}

#[test]
fn fluence_reviews_severity_is_ranked_as_written_by_its_tier_only_when_the_word_has_no_rank() {
    let records = [rec(
        "2026-10-01T00-00-00Z",
        2,
        &[
            row(&json!({ "fp": "info", "severity": "Info" })),
            row(&json!({ "fp": "med", "severity": "Medium" })),
            row(&json!({ "fp": "high" })),
        ],
        &json!({}),
    )];
    let with = |sev: &str, tier: &str| {
        let mut f = finding();
        f.sev = Some(sev.into());
        f.tier = Some(tier.into());
        f
    };
    let b = |fp: &str, f: &Finding| bucket_of(&records, &matched(fp), f, &BTreeMap::new());
    assert_eq!(
        b("info", &with("important", "should-fix")),
        "SEEN_WEAK",
        "Info against should-fix"
    );
    assert_eq!(
        b("med", &with("important", "should-fix")),
        "SEEN_CONFIRMED",
        "Medium against should-fix"
    );
    assert_eq!(
        b("med", &with("critical", "must-fix")),
        "SEEN_WEAK",
        "Medium against Critical"
    );
    assert_eq!(
        b("high", &with("critical", "must-fix")),
        "SEEN_CONFIRMED",
        "High against Critical"
    );
}

#[test]
fn a_resolved_match_keeps_the_decisions_own_keys_first_and_names_the_later_runs() {
    let records = [
        rec("2026-10-01T00-00-00Z", 2, &[row(&json!({}))], &json!({})),
        rec(
            "2026-10-04T00-00-00Z",
            3,
            &[row(&json!({ "disposition": "fixed" }))],
            &json!({}),
        ),
    ];
    // Parsed from text: a JSON fixture would sort the keys this holds to their written order.
    let text = r#"{ "matches": [{ "reason": "same guard", "fp": "fp000001", "rec": "2026-10-01" }, { "rec": "x", "fp": "gone" }] }"#;
    let Ok(Js::Obj(d)) = craft_store::js::parse(text) else {
        panic!()
    };
    let got = classify(
        &finding(),
        None,
        d.get("matches").and_then(Js::as_arr).unwrap(),
        &runs(&records),
        &view(),
        &BTreeMap::new(),
    );
    let text: Vec<String> = got
        .matches
        .iter()
        .map(|m| Js::Obj(m.json.clone()).compact())
        .collect();
    assert_eq!(
        text,
        [
            format!(
                r#"{{"reason":"same guard","fp":"fp000001","rec":"2026-10-01T00-00-00Z","head":"{}","hIdx":2,"missing":false,"before":true,"sev":"High","tier":"confirmed","disp":"open","title":"lock dropped before write","laterRecords":["2026-10-04T00-00-00Z@i3:fixed"]}}"#,
                sha(3).get(..8).unwrap()
            ),
            r#"{"rec":"x","fp":"gone","missing":true,"before":false,"tier":"","sev":""}"#
                .to_owned(),
        ]
    );
}
