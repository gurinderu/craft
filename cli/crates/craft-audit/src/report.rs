//! What a finished audit says: what it read and what it did not, its findings by tier and its
//! verdict, in the review's words — Block on a confirmed Critical or High, Warning on a confirmed
//! Medium, Approve otherwise, and INCOMPLETE in place of Approve (or beside a red verdict) when a
//! file went unread or a finding at Medium or above went unjudged. A file is read only when every
//! lens job over it answered: one not bought by the budget, or whose agent died, is listed in
//! `unread.txt` beside the report, and a resume reads it. The unverified Low and Info findings are
//! counted here and listed in `unverified.md`, as the review holds them apart. The mechanical
//! gate the start ran speaks first (realm @nick/craft, nodes #759, #487): red, it is the verdict,
//! Block, and no lens ran; left unknown, it holds an Approve at Warning and says why. A dimension
//! that did not run holds an Approve at Warning too. Interrupted work stays INCOMPLETE for resume;
//! unavailable tools require a new run after the environment changes (realm @nick/craft, node #774).

use craft_review::profile::Profile;
use craft_review::settle::Tier;
use serde_json::Value;

use crate::plan;
use crate::state::AuditState;

mod entry;
pub mod markdown;
mod summary;
pub mod unverified;

pub use markdown::markdown;
pub use summary::{GateSaid, Summary};

/// The file of the run's unread paths, one a line.
pub const UNREAD: &str = "unread.txt";
/// The file of its unverified Low and Info findings.
pub const UNVERIFIED: &str = "unverified.md";
/// The verdict of an audit whose profiles took no file.
pub const NOTHING: &str = "Approve (nothing to audit)";
/// The verdict of an audit its red gate ended before any lens, as the review's red gate words it.
const BLOCK: &str = "Block";

/// The paths of the jobs of `s` no task answered, each once, in job order.
fn unread(s: &AuditState, profiles: &[Profile], todo: &[plan::Job]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for job in todo {
        let (Some(p), Some(b)) = (
            plan::profile(profiles, &job.profile),
            plan::batch(&s.scout, job),
        ) else {
            continue;
        };
        for f in plan::read_by(p, &job.lens, b) {
            if !out.contains(&f.path) {
                out.push(f.path);
            }
        }
    }
    out
}

/// The verdict the confirmed findings give, an Approve held at Warning when `held` (a gate left
/// unknown, as the review holds it), then made INCOMPLETE when `incomplete`.
#[must_use]
pub fn verdict(settled: &[Value], incomplete: bool, held: bool) -> String {
    let mut worst = "Approve";
    for f in settled.iter().filter(|f| Tier::of(f) == Tier::Confirmed) {
        match f.get("severity").and_then(Value::as_str) {
            Some("Critical" | "High") => worst = "Block",
            Some("Medium") if worst == "Approve" => worst = "Warning",
            _ => {}
        }
    }
    if held && worst == "Approve" {
        worst = "Warning";
    }
    match (incomplete, worst) {
        (false, w) => w.to_owned(),
        (true, "Approve") => "INCOMPLETE".to_owned(),
        (true, w) => format!("{w} (INCOMPLETE)"),
    }
}

/// The lenses of each profile `jobs` names, each once, in job order.
fn lenses_of(jobs: &[plan::Job]) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for j in jobs {
        match out.iter_mut().find(|(p, _)| *p == j.profile) {
            Some((_, lenses)) if lenses.contains(&j.lens) => {}
            Some((_, lenses)) => lenses.push(j.lens.clone()),
            None => out.push((j.profile.clone(), vec![j.lens.clone()])),
        }
    }
    out
}

/// What the gate of `s` says of its verdict: a red gate's line and every lens of `all` not run,
/// or why a gate left unknown holds it ([`craft_review::gate::unknown::reason`]).
fn gate_said(s: &AuditState, all: &[plan::Job]) -> GateSaid {
    match s.gate.exit() {
        Some(exit) => GateSaid {
            red: true,
            line: Some(exit.line),
            not_run: lenses_of(all),
        },
        None => GateSaid {
            red: false,
            line: craft_review::gate::unknown::reason(&s.gate)
                .map(|why| format!("⚠️ At most Warning — {why}")),
            not_run: Vec::new(),
        },
    }
}

/// What tells one settled finding from another once memory has sifted them: memory sets findings
/// aside and moves the refuted last, but rewrites none of these.
fn identity(f: &Value) -> [Option<&Value>; 6] {
    ["file", "line", "title", "source", "severity", "tier"].map(|k| f.get(k))
}

/// Where in `sifted`, memory's list, each finding of `own` at the positions `at` stands, each
/// place taken once; one memory set aside is in none and needs no verifier.
fn sifted_at(sifted: &[Value], own: &[Value], at: &[usize]) -> Vec<usize> {
    let mut taken: Vec<usize> = Vec::new();
    for f in at.iter().filter_map(|&i| own.get(i)) {
        let found = sifted
            .iter()
            .enumerate()
            .position(|(j, g)| !taken.contains(&j) && identity(g) == identity(f));
        taken.extend(found);
    }
    taken
}

/// The audit in `s` as it stands, its findings settled. A red gate ended it before any lens: its
/// verdict is the gate's Block and nothing is left for a resume to read.
#[must_use]
pub fn summary(s: &AuditState, profiles: &[Profile]) -> Summary {
    let all = plan::jobs(&s.scout, profiles);
    let jobs = all.len();
    let gate = gate_said(s, &all);
    let todo = plan::unanswered(all, &s.tasks);
    let pool = crate::pool::pool(&s.seeds, &s.tasks, &s.scout);
    let own = crate::pool::settle(&pool, &s.tasks);
    // Where in the pool's settled findings, which leave the superseded out, each unjudged one stands.
    let live: Vec<usize> = (0..pool.len())
        .filter(|&i| pool.get(i).is_some_and(|p| !p.superseded))
        .collect();
    let at: Vec<usize> = crate::pool::unjudged(&pool, &s.tasks)
        .into_iter()
        .filter_map(|i| live.iter().position(|&j| j == i))
        .collect();
    let (settled, unjudged) = match s.memory.as_ref().filter(|m| m.complete) {
        Some(m) => {
            let unjudged = sifted_at(&m.findings, &own, &at);
            (m.findings.clone(), unjudged)
        }
        None => (own, at),
    };
    let unread = if gate.red() {
        Vec::new()
    } else {
        unread(s, profiles, &todo)
    };
    let mut sum = Summary {
        verdict: String::new(),
        unread,
        jobs,
        answered: jobs - todo.len(),
        settled,
        unjudged,
        left: s
            .scout
            .parts
            .iter()
            .filter_map(|part| plan::profile(profiles, &part.profile))
            .map(|p| (p.id.clone(), crate::lenses::left(p)))
            .collect(),
        gate,
        dimensions: crate::dimensions::said(s),
    };
    sum.verdict = if sum.gate.red() {
        BLOCK.to_owned()
    } else if jobs == 0 {
        NOTHING.to_owned()
    } else {
        let held = sum.gate.line.is_some() || sum.dimension_warning();
        verdict(&sum.settled, sum.incomplete(), held)
    };
    sum
}

#[cfg(test)]
pub(crate) mod tests;
