//! The audit's findings: its gate's tool seeds, then those of its answered lens and dimension tasks
//! in their order, so a later pass's findings join after the earlier ones' and a verifier's indices
//! stay put; only those at Medium and above are verified, as the light review verifies (realm
//! @nick/craft, node #636), and an unused-crate candidate at any severity (node #774) — Critical
//! and High each alone, Medium and candidates in batches of one profile —; each settled by its verifier's vote
//! ([`craft_review::settle::tier_from_votes`]) and finalized by its harm, the only ground of its
//! severity with no changed lines ([`craft_review::settle::finalize`]).

use craft_step::TaskState;
use serde_json::Value;

use crate::dimensions::UNUSED_CRATES;
use crate::kind::AuditKind;
use crate::state::Task;

mod aside;
mod gather;
mod settle;

use aside::same;
pub use aside::{reported, set_aside};
pub use gather::pool;
pub use settle::settle;

/// How many Medium findings one verifier judges, as the review batches them.
pub const BATCH_SIZE: usize = 6;

/// A pooled finding and the profile whose lens raised it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pooled {
    pub profile: String,
    pub finding: Value,
    /// A dimension's finding a later answer of that dimension that ran replaced, or one an answer
    /// that did not run repeated from an earlier standing copy: kept at its place, so the indices
    /// after it stay put, but never verified, settled or counted.
    pub superseded: bool,
}

/// Whether `f` is an unused-crate candidate, which a verifier judges at any severity.
#[must_use]
pub fn candidate(f: &Value) -> bool {
    f.get("source").and_then(Value::as_str) == Some(UNUSED_CRATES)
}

fn severity(f: &Value) -> &str {
    f.get("severity").and_then(Value::as_str).unwrap_or("")
}

/// Whether a verifier judges `f`: at Medium and above, or an unused-crate candidate.
#[must_use]
pub fn verified(f: &Value) -> bool {
    matches!(severity(f), "Critical" | "High" | "Medium") || candidate(f)
}

/// The verdict a verifier gave the pooled finding `i`: the latest answered verifier holding it,
/// at its place in that verifier's batch. An answer missing it judged nothing of it.
#[must_use]
pub fn verdict(tasks: &[Task], i: usize) -> Option<&Value> {
    tasks.iter().rev().find_map(|t| {
        let AuditKind::Verify { findings, .. } = &t.kind else {
            return None;
        };
        let at = u64::try_from(findings.iter().position(|&j| j == i)?).ok()?;
        let answer = t
            .answer
            .as_ref()
            .filter(|_| t.state == TaskState::Answered)?;
        answer
            .get("verdicts")?
            .as_array()?
            .iter()
            .find(|v| v.get("index").and_then(Value::as_u64) == Some(at))
    })
}

/// The pooled findings a verifier must judge — at Medium and above as their lens rated them, the
/// severity that routes them, before their harm caps it — that no verifier gave a verdict: none
/// was handed them yet, or theirs died — less those of `aside`. The report, the finished step and
/// the resume read it less what the last memory sift set aside ([`set_aside`]), which need none
/// as the run ended; a pass's verifiers ([`batches`]) less none, as that pass's sift comes after
/// them and decides anew.
#[must_use]
pub fn unjudged(pool: &[Pooled], tasks: &[Task], aside: &[Value]) -> Vec<usize> {
    pool.iter()
        .enumerate()
        .filter(|(i, p)| !p.superseded && verified(&p.finding) && verdict(tasks, *i).is_none())
        .filter(|(_, p)| !aside.iter().any(|a| same(a, &p.finding)))
        .map(|(i, _)| i)
        .collect()
}

/// Whether a verifier still pending holds the pooled finding `i`.
fn pending(tasks: &[Task], i: usize) -> bool {
    tasks.iter().any(|t| {
        t.state == TaskState::Pending
            && matches!(&t.kind, AuditKind::Verify { findings, .. } if findings.contains(&i))
    })
}

/// The verifier batches the unjudged findings ([`unjudged`]) no pending verifier holds need, each
/// with its profile: a Critical or High finding alone, Medium ones and lower candidates of a profile
/// up to [`BATCH_SIZE`] together. None is left out for what the last memory sift set aside: the
/// pass these verifiers belong to sifts after them.
#[must_use]
pub fn batches(pool: &[Pooled], tasks: &[Task]) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    let mut medium: Vec<(String, Vec<usize>)> = Vec::new();
    let unjudged = unjudged(pool, tasks, &[]);
    for (i, p) in pool.iter().enumerate() {
        if !unjudged.contains(&i) || pending(tasks, i) {
            continue;
        }
        let sev = severity(&p.finding);
        let grouped =
            sev == "Medium" || (candidate(&p.finding) && !matches!(sev, "Critical" | "High"));
        if !grouped {
            out.push((p.profile.clone(), vec![i]));
            continue;
        }
        match medium
            .iter_mut()
            .find(|(profile, group)| *profile == p.profile && group.len() < BATCH_SIZE)
        {
            Some((_, group)) => group.push(i),
            None => medium.push((p.profile.clone(), vec![i])),
        }
    }
    out.extend(medium);
    out
}

#[cfg(test)]
mod tests;
