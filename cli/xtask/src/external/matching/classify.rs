//! The bucket of one decided finding, and the coverage it is read from.

use std::collections::BTreeMap;

use craft_store::js::Js;

use super::{Resolved, resolve_matches, short};
use crate::external::github::PrView;
use crate::external::parse::{Finding, Reply};
use crate::external::runs::{Run, reviewed};
use crate::external::text::date_ms;

pub const BUCKETS: [&str; 6] = [
    "SEEN_CONFIRMED",
    "SEEN_WEAK",
    "SEEN_LATER",
    "NOT_SEEN_COVERED",
    "NOT_SEEN_UNCOVERED",
    "UNCLEAR",
];

/// craft's severities, ranked.
pub fn craft_rank(sev: &str) -> i64 {
    match sev {
        "Critical" => 4,
        "High" => 3,
        "Medium" => 2,
        "Low" => 1,
        _ => 0,
    }
}

/// The external reviewer's words, ranked.
fn ext_rank(word: Option<&str>) -> i64 {
    match word.unwrap_or_default() {
        "critical" => 4,
        "must-fix" | "high" => 3,
        "should-fix" | "medium" => 2,
        "optional" | "low" => 1,
        _ => 0,
    }
}

/// The runs that reviewed the finding's file: `at_head` — complete runs (neither dead nor delta) from the
/// reviewer's commit up to their own "Fixed at"; `others` — every other run that reviewed it, dead ones included.
struct Coverage<'a> {
    ig_idx: i64,
    fix_idx: f64,
    at_head: Vec<&'a Run>,
    others: Vec<&'a Run>,
    strong: usize,
    replies: Vec<String>,
}

#[expect(clippy::cast_precision_loss, reason = "a commit's place in one PR")]
fn coverage<'a>(f: &Finding, runs: &'a [Run], pr: &PrView, rep: &[Reply]) -> Coverage<'a> {
    let index = |found: Option<usize>| found.and_then(|i| i64::try_from(i).ok()).unwrap_or(-1);
    let sha_idx = |sha: &str| index(pr.commits.iter().position(|c| c.starts_with(sha)));
    let ig_idx = index(
        pr.commits
            .iter()
            .position(|c| Some(c) == f.round.head.as_ref()),
    );
    // A "Fixed at" commit not on the PR (force-pushed away) bounds nothing: the first fix on the PR does.
    let fix_at = rep
        .iter()
        .filter(|x| x.status == "fixed")
        .map(|x| sha_idx(&x.sha))
        .find(|i| *i >= 0)
        .unwrap_or(-1);
    let fix_idx = if fix_at >= 0 {
        fix_at as f64
    } else {
        f64::INFINITY
    };
    let touching: Vec<&Run> = runs
        .iter()
        .filter(|r| reviewed(r, f.path.as_deref()))
        .collect();
    let at_head: Vec<&Run> = touching
        .iter()
        .copied()
        .filter(|r| {
            !r.dead && !r.delta && ig_idx >= 0 && r.h_idx >= ig_idx && (r.h_idx as f64) < fix_idx
        })
        .collect();
    let still = rep
        .iter()
        .filter(|x| x.status == "still present")
        .map(|x| sha_idx(&x.sha));
    let last_seen = still.fold(ig_idx, i64::max);
    Coverage {
        ig_idx,
        fix_idx,
        others: touching
            .iter()
            .copied()
            .filter(|r| !at_head.iter().any(|a| std::ptr::eq(*a, *r)))
            .collect(),
        strong: at_head.iter().filter(|r| r.h_idx <= last_seen).count(),
        at_head,
        replies: rep
            .iter()
            .map(|x| format!("{}@{}", x.status, sha_idx(&x.sha)))
            .collect(),
    }
}

/// Seen before the reviewer's round: confirmed at no more than one rank below theirs is `SEEN_CONFIRMED`, else
/// `SEEN_WEAK`; seen only after it, `SEEN_LATER`.
fn seen_bucket(f: &Finding, matches: &[Resolved]) -> Option<&'static str> {
    let found: Vec<&Resolved> = matches.iter().filter(|m| !m.missing).collect();
    // The severity as written when it has a rank of its own (Critical keeps 4, above must-fix); the tier only for a
    // word without one.
    let rank = match ext_rank(f.sev.as_deref()) {
        0 => ext_rank(f.tier.as_deref()),
        r => r,
    };
    let pre: Vec<&&Resolved> = found.iter().filter(|m| m.before).collect();
    if !pre.is_empty() {
        let confirmed = pre
            .iter()
            .any(|m| m.tier == "confirmed" && craft_rank(&m.sev) >= rank - 1);
        return Some(if confirmed {
            "SEEN_CONFIRMED"
        } else {
            "SEEN_WEAK"
        });
    }
    (!found.is_empty()).then_some("SEEN_LATER")
}

/// Not seen: a complete run at the head misses it; no run that could have seen it is uncovered; any other — a dead
/// run at the head, or runs only at earlier heads, where the defect may not yet exist — unclear.
#[expect(clippy::cast_precision_loss, reason = "a commit's place in one PR")]
fn unseen_bucket(c: &Coverage<'_>) -> &'static str {
    if !c.at_head.is_empty() {
        return "NOT_SEEN_COVERED";
    }
    if c.others.iter().all(|r| r.h_idx as f64 >= c.fix_idx) {
        "NOT_SEEN_UNCOVERED"
    } else {
        "UNCLEAR"
    }
}

/// A decided finding's bucket and what it was read from.
pub struct Classified {
    pub bucket: String,
    pub ig_idx: i64,
    pub fix_idx: Option<f64>,
    pub replies: Vec<String>,
    pub matches: Vec<Resolved>,
    pub covered_at_head: Vec<(String, Option<String>)>,
    pub covered_elsewhere: usize,
    pub covered_strong: usize,
}

/// The bucket of one decided finding: the decision's own when it names one, else as it was seen, else as it was
/// covered.
pub fn classify(
    f: &Finding,
    bucket: Option<&str>,
    matches: &[Js],
    runs: &[Run],
    pr: &PrView,
    replies: &BTreeMap<u64, Vec<Reply>>,
) -> Classified {
    let rep = f
        .root_id
        .and_then(|id| replies.get(&id.to_bits()))
        .map_or(&[][..], Vec::as_slice);
    let c = coverage(f, runs, pr, rep);
    let matches = resolve_matches(matches, runs, date_ms(&f.round.at));
    let bucket = bucket
        .or_else(|| seen_bucket(f, &matches))
        .unwrap_or_else(|| unseen_bucket(&c));
    Classified {
        bucket: bucket.to_owned(),
        ig_idx: c.ig_idx,
        fix_idx: c.fix_idx.is_finite().then_some(c.fix_idx),
        replies: c.replies,
        covered_at_head: c
            .at_head
            .iter()
            .map(|r| (r.ts.clone(), short(r.head.as_deref())))
            .collect(),
        covered_elsewhere: c.others.len(),
        covered_strong: c.strong,
        matches,
    }
}
