//! The reviewer's findings on one PR, one per id, each at its earliest round.

use std::collections::BTreeSet;

use regex::Regex;

use super::{Finding, Options, Round, by_reviewer};
use crate::external::github::{Comment, PrView, Review};
use crate::external::patterns::{Patterns, severity_in, tier_of};
use crate::external::text::{date_ms, slice16};

/// A review submitted within this long before the comment's creation still counts as its round.
const ROUND_SLACK_MS: f64 = 120_000.0;

/// The reviewer's earliest review on the comment's commit, submitted at or after it less the slack: the round.
fn round_of(c: &Comment, mine: &[&Review]) -> Round {
    let at = date_ms(&c.created_at) - ROUND_SLACK_MS;
    let mut on: Vec<&&Review> = mine
        .iter()
        .filter(|r| r.commit == c.original_commit_id && date_ms(&r.submitted_at) >= at)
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
    let sev = severity_in(&c.body, o.sev_re);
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
    let sev = p.heading_severity(heading, o.sev_re);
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

/// One per id, at its earliest round.
fn keep(found: &mut Vec<Finding>, f: Finding) {
    let Some(have) = found.iter_mut().find(|x| x.id == f.id) else {
        found.push(f);
        return;
    };
    have.rounds += 1;
    if date_ms(&f.round.at) < date_ms(&have.round.at) {
        have.round = f.round;
    }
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
/// carries no id is a status note (`unanchored`), and review bodies add findings that have no inline anchor;
/// without it, a finding's id is its root comment's GitHub id. A comment craft posted is never one; with `marked`,
/// only the reviewer's posts carrying fluence-review's marks count. `ex_re` drops a finding by its first line, and
/// every other one under the same id with it; `aside_pre_existing` sets a Pre-existing one (a defect the PR did not
/// introduce) aside into its own count, out of the findings and the exclusions.
pub fn parse_findings(p: &Patterns, pr: &PrView, comments: &[Comment], o: &Options<'_>) -> Parsed {
    let mine: Vec<&Review> = pr
        .reviews
        .iter()
        .filter(|r| !r.body.is_empty() && by_reviewer(p, &r.login, &r.body, o.reviewers, o.marked))
        .collect();
    let roots = comments.iter().filter(|c| {
        c.in_reply_to.is_none() && by_reviewer(p, &c.login, &c.body, o.reviewers, o.marked)
    });
    let inline: Vec<Option<Finding>> = roots.map(|c| inline_finding(c, o, &mine)).collect();
    let unanchored = inline.iter().filter(|f| f.is_none()).count();
    let mut raws: Vec<Finding> = inline.into_iter().flatten().collect();
    if o.id_re.is_some() {
        let more: Vec<Finding> = body_findings(p, &mine, o)
            .into_iter()
            .filter(|f| !raws.iter().any(|x| x.id == f.id))
            .collect();
        raws.extend(more);
    }
    let pre = |f: &&Finding| o.aside_pre_existing && f.sev.as_deref() == Some("pre-existing");
    let aside: BTreeSet<String> = raws.iter().filter(pre).map(|f| f.id.clone()).collect();
    let dropped: BTreeSet<String> = raws
        .iter()
        .filter(|f| !aside.contains(&f.id) && o.ex_re.is_some_and(|re| re.is_match(&f.ctx)))
        .map(|f| f.id.clone())
        .collect();
    let mut findings = Vec::new();
    for f in raws {
        if !dropped.contains(&f.id) && !aside.contains(&f.id) {
            keep(&mut findings, f);
        }
    }
    Parsed {
        findings,
        excluded: dropped.len(),
        unanchored,
        pre_existing: aside.len(),
    }
}
