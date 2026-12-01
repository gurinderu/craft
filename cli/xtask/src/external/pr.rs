//! One PR matched: its findings with their candidates (and, given decisions, their buckets), its runs, and the
//! precision side — craft's confirmed Medium+ rows no decision matched.

use std::collections::BTreeSet;

use craft_store::js::{Js, Obj};

use super::github::{Comment, PrView};
use super::matching::{Candidate, Classified, classify, craft_rank, rank_candidates};
use super::parse::{Finding, Options, parse_findings, status_replies};
use super::patterns::Patterns;
use super::runs::{Run, branch_runs};

/// One finding's result.
pub struct Matched {
    pub finding: Finding,
    pub n_cands: usize,
    pub cands: Vec<Candidate>,
    pub note: Option<Js>,
    pub classified: Option<Classified>,
}

impl Matched {
    /// The bucket, when there is a non-empty one.
    pub fn bucket(&self) -> Option<&str> {
        self.classified
            .as_ref()
            .map(|c| c.bucket.as_str())
            .filter(|b| !b.is_empty())
    }
}

/// A confirmed Medium+ ledger row no decision matched.
pub struct CraftOnly {
    pub fp: String,
    pub file: String,
    pub line: Option<f64>,
    pub sev: String,
    pub disp: String,
    pub title: String,
    pub first_run: String,
}

pub struct PrMatch {
    pub head: String,
    /// The repository matched (`--repo`), and the head branch's own when gh names it.
    pub repo: String,
    pub head_repo: Option<String>,
    /// Whether a run on the head branch's name counts as the PR's ([`branch_runs`]).
    pub by_branch: bool,
    pub commits: usize,
    pub reviewers: Vec<String>,
    /// The reviewers read in fluence-review's format.
    pub marked: Vec<String>,
    pub excluded: usize,
    pub unanchored: usize,
    pub pre_existing: usize,
    pub results: Vec<Matched>,
    pub runs: Vec<Run>,
    pub delta_runs: usize,
    pub craft_only: Option<Vec<CraftOnly>>,
}

/// Confirmed Medium+ ledger rows no decision matched, once per file and fingerprint, at the first run that filed it.
pub fn craft_only(runs: &[Run], matched: &BTreeSet<String>) -> Vec<CraftOnly> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for run in runs {
        for l in &run.ledger {
            let kept =
                l.tier == "confirmed" && craft_rank(&l.severity) >= 2 && !matched.contains(&l.fp);
            if kept && seen.insert(format!("{}|{}", l.file, l.fp)) {
                out.push(CraftOnly {
                    fp: l.fp.clone(),
                    file: l.file.clone(),
                    line: l.line,
                    sev: l.severity.clone(),
                    disp: l.disposition.clone(),
                    title: l.title.clone(),
                    first_run: run.ts.clone(),
                });
            }
        }
    }
    out
}

/// What one PR is matched over.
pub struct Input<'a> {
    /// `--repo`, `owner/name`.
    pub repo: &'a str,
    pub pr: &'a PrView,
    pub comments: &'a [Comment],
    pub records: &'a [Obj],
    pub projects: &'a [String],
    pub options: &'a Options<'a>,
    /// The decisions file; `None`: candidates only, no bucket and no precision side.
    pub decisions: Option<&'a Obj>,
    pub n: u64,
    pub top: usize,
}

/// One PR matched.
pub fn match_pr(p: &Patterns, i: &Input<'_>) -> PrMatch {
    let o = i.options;
    let parsed = parse_findings(p, i.pr, i.comments, o);
    let by_branch = i.pr.head_in(i.repo);
    let runs = branch_runs(i.records, i.pr, i.projects, by_branch);
    let replies = status_replies(p, i.comments, o.reviewers, o.marked);
    let empty = Obj::new();
    let results: Vec<Matched> = parsed
        .findings
        .into_iter()
        .map(|f| {
            let mut cands = rank_candidates(p, &f, &runs);
            let n_cands = cands.len();
            cands.truncate(i.top);
            let Some(decisions) = i.decisions else {
                return Matched {
                    finding: f,
                    n_cands,
                    cands,
                    note: None,
                    classified: None,
                };
            };
            let d = decisions
                .get(format!("{}:{}", i.n, f.id).as_str())
                .and_then(Js::as_obj)
                .unwrap_or(&empty);
            let bucket = d.get("bucket").and_then(Js::as_str);
            let matches = d.get("matches").and_then(Js::as_arr).unwrap_or_default();
            let classified = classify(&f, bucket, matches, &runs, i.pr, &replies);
            let note = d.get("note").filter(|v| !matches!(v, Js::Null)).cloned();
            Matched {
                finding: f,
                n_cands,
                cands,
                note,
                classified: Some(classified),
            }
        })
        .collect();
    let matched: BTreeSet<String> = results
        .iter()
        .filter_map(|r| r.classified.as_ref())
        .flat_map(|c| {
            c.matches
                .iter()
                .filter(|m| !m.missing)
                .filter_map(|m| m.fp.clone())
        })
        .collect();
    PrMatch {
        head: i.pr.head_ref.clone(),
        repo: i.repo.to_owned(),
        head_repo: i.pr.head_repo.clone(),
        by_branch,
        commits: i.pr.commits.len(),
        reviewers: o.reviewers.to_vec(),
        marked: o.marked.to_vec(),
        excluded: parsed.excluded,
        unanchored: parsed.unanchored,
        pre_existing: parsed.pre_existing,
        delta_runs: runs.iter().filter(|r| r.delta).count(),
        craft_only: i.decisions.map(|_| craft_only(&runs, &matched)),
        results,
        runs,
    }
}

mod counts;

pub use counts::{sev_label, tally, unmatched_decisions};

#[cfg(test)]
mod tests;
