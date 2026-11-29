//! An external reviewer's finding matched against craft's review ledgers on the same branch: the ledger rows it may
//! be (same file and a line within [`WINDOW`] of an anchor, or a symbol the finding names), and — once a human or
//! agent has judged which rows share its mechanism (the decisions file) — whether craft saw it, and when. The
//! measurement is realm @nick/craft, node #378, of transformation #368; a command and not an agent, as deterministic
//! work (#375).

use std::collections::BTreeSet;

use craft_store::js::Obj;

use super::parse::Finding;
use super::patterns::Patterns;
use super::runs::Run;
use super::text::{date_ms, round3};

pub const WINDOW: f64 = 15.0;

/// A ledger row the finding may be.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub rec: String,
    pub head: Option<String>,
    pub fp: String,
    pub file: String,
    pub line: Option<f64>,
    pub sev: String,
    pub tier: String,
    pub disp: String,
    pub title: String,
    pub score: f64,
    pub before: bool,
}

/// A decided match, located in the runs: its JSON form, and what the bucket is read from.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub json: Obj,
    pub fp: Option<String>,
    pub missing: bool,
    pub before: bool,
    pub tier: String,
    pub sev: String,
}

/// The first eight characters of a commit.
pub fn short(sha: Option<&str>) -> Option<String> {
    sha.map(|s| s.chars().take(8).collect())
}

/// A file and the line span a finding cites.
struct Anchor {
    file: String,
    lo: f64,
    hi: f64,
}

/// The finding's own line plus every `path:line(-line)` its body cites.
fn anchors(p: &Patterns, f: &Finding) -> Vec<Anchor> {
    let num = |m: Option<regex::Match<'_>>| m.and_then(|m| m.as_str().parse::<f64>().ok());
    let mut refs: Vec<Anchor> = p
        .anchor
        .captures_iter(&f.body)
        .filter_map(|c| {
            let lo = num(c.get(2))?;
            Some(Anchor {
                file: c.get(1)?.as_str().to_owned(),
                lo,
                hi: num(c.get(3)).unwrap_or(lo),
            })
        })
        .collect();
    if let (Some(path), Some(line)) = (f.path.as_ref().filter(|p| !p.is_empty()), f.line) {
        refs.push(Anchor {
            file: path.clone(),
            lo: line,
            hi: line,
        });
    }
    refs
}

fn tokens(p: &Patterns, s: &str) -> BTreeSet<String> {
    let lower = s.to_lowercase();
    p.token
        .find_iter(&lower)
        .map(|m| m.as_str().to_owned())
        .collect()
}

fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let i = a.intersection(b).count();
    let union = a.len() + b.len() - i;
    #[expect(clippy::cast_precision_loss, reason = "word counts of one comment")]
    let (i, union) = (i as f64, union.max(1) as f64);
    i / union
}

/// Ledger rows the finding may be, the likeliest first by word overlap; `before` — filed by the finding's round.
pub fn rank_candidates(p: &Patterns, f: &Finding, runs: &[Run]) -> Vec<Candidate> {
    let refs = anchors(p, f);
    let words = tokens(p, &f.body);
    let cutoff = date_ms(&f.round.at);
    let near = |l: &super::runs::Row| {
        l.line.is_some_and(|n| {
            refs.iter()
                .any(|x| l.file == x.file && n >= x.lo - WINDOW && n <= x.hi + WINDOW)
        })
    };
    let named = |l: &super::runs::Row| {
        f.path.as_deref() == Some(l.file.as_str())
            && !l.symbol.is_empty()
            && f.body.contains(&l.symbol)
    };
    let mut out: Vec<Candidate> = runs
        .iter()
        .flat_map(|run| {
            run.ledger
                .iter()
                .filter(|l| named(l) || near(l))
                .map(|l| Candidate {
                    rec: run.ts.clone(),
                    head: short(run.head.as_deref()),
                    fp: l.fp.clone(),
                    file: l.file.clone(),
                    line: l.line,
                    sev: l.severity.clone(),
                    tier: l.tier.clone(),
                    disp: l.disposition.clone(),
                    title: l.title.clone(),
                    score: round3(jaccard(
                        &words,
                        &tokens(p, &format!("{} {}", l.title, l.why)),
                    )),
                    before: run.at <= cutoff,
                })
        })
        .collect();
    out.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

mod classify;
mod resolve;

pub use classify::{BUCKETS, Classified, classify, craft_rank};
pub use resolve::resolve_matches;

#[cfg(test)]
pub mod tests;
