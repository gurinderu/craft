//! The memory's look at the candidates once the lenses searched and the duplicates merged, before
//! any goes to a verifier (realm @nick/craft, node #847): only what a record answers with no model
//! call and no fact verification could still change leaves then — a decision matching a finding
//! outright, its scope unchanged and no verifier's raise able to bring it back (#196, #602); a rule
//! naming the finding's tool rule exactly, never for a Critical (#273); a finding repeating one a
//! rule's verdict still covers, nothing it was judged on changed. A finding repeating a prior
//! still live is left to be folded into it first. Each one set aside keeps its record's id and
//! why it was not verified, its tier `skipped`; everything else goes on to verification and the
//! memory's judges after it, unchanged.

mod basis;
mod lens;
mod mark;
mod reuse;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde_json::Value;

use super::apply::{self, Prepared};
use super::matching::{self, Plan};
use super::{Memory, PriorDecision, against, priors, rules};
use crate::rereview::{self, Chain};
use crate::tool;

pub(in crate::memory) use basis::stamp_all;
pub(in crate::memory) use lens::{is_lens_aside, owner_section, section};
pub(crate) use mark::SKIPPED;

/// What the look before verification did: the findings that go on, and its notes.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Before {
    pub kept: Vec<Value>,
    pub notes: Vec<String>,
}

/// How many findings each way set aside: by a decision, by a tool rule, by an earlier cover.
#[derive(Debug, Clone, Copy, Default)]
struct Counts {
    decided: usize,
    tooled: usize,
    reused: usize,
}

impl Memory {
    /// Sets aside among `findings` what a record answers with no model call, `chain` the run's
    /// priors and `focus` its reviewed paths, each record's scope checked by git in `repo`.
    pub(crate) fn before_verify(
        &mut self,
        repo: &Path,
        findings: Vec<Value>,
        chain: &Chain,
        focus: &[String],
    ) -> Before {
        // A finding a lens raised against a record skips the sieve: no record sets it aside
        // (realm @nick/craft, node #874).
        let live: Vec<bool> = findings
            .iter()
            .map(|f| rereview::live_repeat(chain, f) || against::record_of(f).is_some())
            .collect();
        let open: Vec<Value> = findings
            .iter()
            .zip(&live)
            .filter(|(_, l)| !**l)
            .map(|(f, _)| f.clone())
            .collect();
        let check = |ds: &[&PriorDecision]| priors::scope_check(repo, ds);
        let p = apply::prepare(&open, &self.decisions, &check, focus);
        let (rules, _) = rules::active(&self.decisions);
        let mut plans = p.plans.iter();
        let (mut out, mut n) = (Before::default(), Counts::default());
        for (f, live) in findings.into_iter().zip(live) {
            let plan = if live { None } else { plans.next() };
            if live {
                out.kept.push(f);
            } else if let Some(g) = decided(&f, plan, &p) {
                self.set_aside.push(g);
                n.decided += 1;
            } else if reuse::repeats_covered(&f, &rules, chain) {
                n.reused += 1;
            } else if let Some(g) = tooled(&f, plan, &rules) {
                self.set_aside.push(g);
                n.tooled += 1;
            } else {
                out.kept.push(f);
            }
        }
        out.notes = mark::notes(n.decided, n.tooled, n.reused, out.kept.len());
        out
    }
}

/// `f` set aside by the decision matching it outright under `plan`, when nothing verification
/// may establish could raise it again: no other record is a candidate the judge would decide, its
/// scope is unchanged, and — unless a human decided it — no harm it claims could raise it to High.
fn decided(f: &Value, plan: Option<&Plan>, prepared: &Prepared) -> Option<Value> {
    let plan = plan.filter(|plan| plan.disputed.is_empty())?;
    let sure = plan.sure.as_ref()?;
    let d = prepared.ds.get(sure.at)?;
    let raisable = !matching::human_decision(d) && crate::harm::raise::may_be_must_fix(f);
    if raisable || !apply::reraise_reason(f, d, &prepared.scope).is_empty() {
        return None;
    }
    let why = format!(
        "set aside before verification by {} {}, which matches it outright with its scope unchanged — no verifier spent",
        d.kind.label(),
        d.id
    );
    let g = apply::set_aside(f, d, &format!("{} · {why}", sure.how), "why");
    Some(mark::skipped(f, g, &why))
}

/// `f` covered by the first rule in force among `rules` naming its tool rule exactly: a gate
/// tool's finding alone, no decision a candidate for it, never a Critical.
fn tooled(f: &Value, plan: Option<&Plan>, rules: &[&PriorDecision]) -> Option<Value> {
    let lenses = tool::finding_lenses(f);
    let tool_only = !lenses.is_empty() && lenses.iter().all(|l| tool::is_tool_lens(l));
    let undecided = plan.is_none_or(|p| p.sure.is_none() && p.disputed.is_empty());
    let key = tool::rule_key(f);
    if !tool_only || !undecided || key.is_empty() || rules::is_critical(f) {
        return None;
    }
    let r = rules
        .iter()
        .find(|r| tool::rule_key_of(&r.tool_rule) == key && rules::candidate(f, r))?;
    let why = format!(
        "covered before verification by rule {}, which names this finding's tool rule `{key}` exactly — no verifier or rule judge spent",
        r.id
    );
    let g = rules::covered_as(f, r, &why, "why");
    Some(mark::skipped(f, basis::stamped(g, r), &why))
}
