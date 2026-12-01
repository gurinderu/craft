//! The reviewer's findings on one PR, one per id, each at its earliest round.

use std::collections::BTreeSet;

use regex::Regex;

use super::join::{Raw, joined};
use super::{Finding, Options, Round, by_reviewer};
use crate::external::github::{Comment, PrView, Review};
use crate::external::patterns::{Patterns, severity_in, tier_of};
use crate::external::text::{date_ms, slice16};

/// A review submitted within this long before the comment's creation still counts as its round.
const ROUND_SLACK_MS: f64 = 120_000.0;

/// The comment author's own earliest review on the comment's commit, submitted at or after it less the slack: the
/// round.
fn round_of(c: &Comment, mine: &[&Review]) -> Round {
    let at = date_ms(&c.created_at) - ROUND_SLACK_MS;
    let mut on: Vec<&&Review> = mine
        .iter()
        .filter(|r| {
            r.login == c.login && r.commit == c.original_commit_id && date_ms(&r.submitted_at) >= at
        })
        .collect();
    on.sort_by(|a, b| {
        date_ms(&a.submitted_at)
            .partial_cmp(&date_ms(&b.submitted_at))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let at = on
        .first()
        .map_or_else(|| c.created_at.clone(), |r| r.submitted_at.clone());
    Round {
        at,
        head: c.original_commit_id.clone(),
    }
}

/// Only the first match can supply the id; an empty match supplies none.
fn matched_id(re: &Regex, text: &str) -> Option<String> {
    let id = re.find(text)?.as_str();
    (!id.is_empty()).then(|| id.to_owned())
}

/// A root comment as a finding; `None` when `id_re` finds no id in it. Without `id_re` the id is the root
/// comment's own GitHub id (`r<id>`, as in its `#discussion_r<id>` link): a line moves with every push, the id not.
fn inline_finding(c: &Comment, o: &Options<'_>, mine: &[&Review]) -> Option<Finding> {
    let id = match o.id_re {
        Some(re) => matched_id(re, &c.body)?,
        None => format!(
            "r{}",
            c.id.map_or_else(|| "undefined".to_owned(), craft_store::js::number_text)
        ),
    };
    let sev = severity_in(&c.body, o.sev_for(&c.login));
    Some(Finding {
        id,
        path: c.path.clone(),
        line: c.line,
        tier: tier_of(sev.as_deref()),
        sev,
        body: c.body.clone(),
        ctx: c.body.split('\n').next().unwrap_or_default().to_owned(),
        url: c.html_url.clone(),
        root_id: c.id,
        round: round_of(c, mine),
        rounds: 1,
    })
}

/// A `- **…**` bullet of a review body that carries an id, as a finding.
fn bullet_finding(
    p: &Patterns,
    l: &str,
    heading: &str,
    r: &Review,
    o: &Options<'_>,
) -> Option<Finding> {
    let re = o.id_re?;
    if !p.bullet.is_match(l) {
        return None;
    }
    let id = matched_id(re, l)?;
    let loc = p.location.captures(l);
    let sev = p.heading_severity(heading, o.sev_for(&r.login));
    Some(Finding {
        id,
        path: loc
            .as_ref()
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_owned()),
        line: loc
            .as_ref()
            .and_then(|c| c.get(2))
            .and_then(|m| m.as_str().parse::<f64>().ok()),
        tier: tier_of(sev.as_deref()),
        sev,
        body: l.to_owned(),
        ctx: format!("{heading} {}", slice16(l, 120)),
        url: None,
        root_id: None,
        round: Round {
            at: r.submitted_at.clone(),
            head: r.commit.clone(),
        },
        rounds: 1,
    })
}

/// Findings listed only in review bodies, under their `##`–`####` headings.
fn body_findings(p: &Patterns, mine: &[&Review], o: &Options<'_>) -> Vec<Finding> {
    let mut out = Vec::new();
    for r in mine {
        let mut heading = String::new();
        for l in r.body.split('\n') {
            if let Some(h) = p.heading.captures(l) {
                h.get(1).map_or("", |m| m.as_str()).clone_into(&mut heading);
            } else if let Some(f) = bullet_finding(p, l, &heading, r, o) {
                out.push(f);
            }
        }
    }
    out
}

/// The reviewer's reviews that time rounds and hold body findings: a marked reviewer's only with fluence-review's
/// marks, or with no body at all — an inline-only review, whose submission still times its comments.
fn reviews_of<'a>(p: &Patterns, pr: &'a PrView, o: &Options<'_>) -> Vec<&'a Review> {
    pr.reviews
        .iter()
        .filter(|r| {
            let marks = if r.body.is_empty() { &[][..] } else { o.marked };
            by_reviewer(p, &r.login, &r.body, o.reviewers, marks)
        })
        .collect()
}

/// What [`parse_findings`] read: the findings, and how many were excluded, had no id, or were set aside.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub findings: Vec<Finding>,
    pub excluded: usize,
    pub unanchored: usize,
    pub pre_existing: usize,
}

/// The reviewer's findings on one PR, one per id, each at its earliest round. With `id_re`, a root comment that
/// carries no id is a status note (`unanchored`), and review bodies add findings — and earlier rounds of inline
/// ones; without it, a finding's id is its root comment's GitHub id. A comment craft posted is never one; of a
/// `marked` reviewer only the posts carrying fluence-review's marks count. `ex_re` drops a finding by its first line, and
/// every other one under the same id with it; `aside_pre_existing` sets a Pre-existing one (a defect the PR did not
/// introduce) aside into its own count, out of the findings and the exclusions.
pub fn parse_findings(p: &Patterns, pr: &PrView, comments: &[Comment], o: &Options<'_>) -> Parsed {
    let mine = reviews_of(p, pr, o);
    let roots = comments.iter().filter(|c| {
        c.in_reply_to.is_none() && by_reviewer(p, &c.login, &c.body, o.reviewers, o.marked)
    });
    let inline: Vec<Option<Finding>> = roots.map(|c| inline_finding(c, o, &mine)).collect();
    let unanchored = inline.iter().filter(|f| f.is_none()).count();
    let mut raws: Vec<Raw> = inline
        .into_iter()
        .flatten()
        .map(|f| Raw { f, thread: true })
        .collect();
    if o.id_re.is_some() {
        let body = body_findings(p, &mine, o).into_iter();
        raws.extend(body.map(|f| Raw { f, thread: false }));
    }
    // An id with an inline thread is judged by its threads alone: a later body listing it again under a heading
    // ("Seen before") joins its rounds, never decides whether it counts.
    let threaded: BTreeSet<&str> = raws
        .iter()
        .filter(|r| r.thread)
        .map(|r| r.f.id.as_str())
        .collect();
    let judged: Vec<&Raw> = raws
        .iter()
        .filter(|r| r.thread || !threaded.contains(r.f.id.as_str()))
        .collect();
    let pre = |r: &&&Raw| o.aside_pre_existing && r.f.sev.as_deref() == Some("pre-existing");
    let aside: BTreeSet<String> = judged.iter().filter(pre).map(|r| r.f.id.clone()).collect();
    let dropped: BTreeSet<String> = judged
        .iter()
        .filter(|r| !aside.contains(&r.f.id) && o.ex_re.is_some_and(|re| re.is_match(&r.f.ctx)))
        .map(|r| r.f.id.clone())
        .collect();
    raws.retain(|r| !dropped.contains(&r.f.id) && !aside.contains(&r.f.id));
    Parsed {
        findings: joined(raws),
        excluded: dropped.len(),
        unanchored,
        pre_existing: aside.len(),
    }
}
