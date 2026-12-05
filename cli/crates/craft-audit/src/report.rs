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
pub mod gone;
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

/// The verdict the confirmed findings give, a broken form rule of the repository counted at most
/// Medium ([`crate::repo_rule::counted`]), an Approve held at Warning when `held` (a gate left
/// unknown, as the review holds it), then made INCOMPLETE when `incomplete`.
#[must_use]
pub fn verdict(settled: &[Value], incomplete: bool, held: bool) -> String {
    let mut worst = "Approve";
    for f in settled.iter().filter(|f| Tier::of(f) == Tier::Confirmed) {
        match crate::repo_rule::counted(f) {
            "Critical" | "High" => worst = "Block",
            "Medium" if worst == "Approve" => worst = "Warning",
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

/// The audit in `s` as it stands, its findings settled, each outside the requested scope marked
/// ([`crate::scope::mark`]). A red gate ended it before any lens: its verdict is the gate's Block
/// and nothing is left for a resume to read.
#[must_use]
pub fn summary(s: &AuditState, profiles: &[Profile]) -> Summary {
    let all = plan::jobs(&s.scout, profiles);
    let jobs = all.len();
    let gate = gate_said(s, &all);
    let todo = plan::unanswered(all, &s.tasks);
    let pool = crate::pool::pool(&s.seeds, &s.tasks, &s.scout);
    let reported = crate::pool::reported(s, &pool);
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
        settled: crate::scope::mark(s, reported.settled),
        unjudged: reported.unjudged,
        left: s
            .scout
            .parts
            .iter()
            .filter_map(|part| plan::profile(profiles, &part.profile))
            .map(|p| (p.id.clone(), crate::lenses::left(p)))
            .collect(),
        gate,
        dimensions: crate::dimensions::said(s),
        gone: gone::Gone {
            unverifiable: reported.unverifiable,
            lenses: gone::lenses(s, profiles),
            unlisted: gone::unlisted(s, profiles),
        },
    };
    sum.verdict = if sum.gate.red() {
        BLOCK.to_owned()
    } else if jobs == 0 && !sum.gone.holds() && !gone::lensed(s) {
        NOTHING.to_owned()
    } else {
        let held = sum.gate.line.is_some() || sum.dimension_warning() || sum.gone.holds();
        verdict(&sum.settled, sum.incomplete(), held)
    };
    sum
}

#[cfg(test)]
pub(crate) mod tests;
