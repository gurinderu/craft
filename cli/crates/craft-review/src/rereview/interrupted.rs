//! The round link a run leaves when it ends INCOMPLETE (realm @nick/craft, nodes #982, #993).
//!
//! Whether stopped on a limit, stopped by its driver before the binary finished it, or finished
//! with an INCOMPLETE verdict (for example a lens or verifier that never returned), the link keeps
//! the findings the run has, marked incomplete, so the branch's next round builds on it rather
//! than silently on an older round.
//!
//! What it has is held conservatively: no prior is closed by an INCOMPLETE round — one its
//! adjudicator judged resolved stays open, and one its carry-check judged unchanged stays
//! dismissed — and the next round reads again from where this one's lenses started
//! ([`crate::chain::RoundRecord::from`]), so what it never read, and what its lenses found but no
//! verifier judged, is read again.

use std::path::Path;

use serde_json::Value;

use super::absorb::LEDGER_DUP;
use super::{Chain, Fate};
use crate::absorbed::without_resolved;
use crate::chain;
use crate::critic::Stage;
use crate::git;
use crate::ledger::{LedgerRow, matches_prior};
use crate::prompts::ReScope;
use crate::report::Tier;
use crate::state::{Phase, RunState, StateError};

/// How a round link that could not be left is said, before why.
pub const NOT_LEFT: &str = "the round link of this run was not left";

/// Whether `among` holds the finding `f`: the same file, line and title.
fn holds(among: &[Value], f: &Value) -> bool {
    let site = |f: &Value| {
        let text = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        (
            text("file"),
            f.get("line").and_then(Value::as_i64),
            text("title"),
        )
    };
    among.iter().any(|g| site(g) == site(f))
}

/// Whether `f` is the dropped finding `host` found again: the same defect by its words, and not
/// told apart by a gate tool — never by the same file and rule alone, which a different defect
/// shares, nor by the dropped round's line, which the change since may have moved. A re-find in
/// other words is carried twice, the lesser harm: a finding is never lost (realm @nick/craft, node
/// #982).
fn found_again(f: &Value, host: &Value) -> bool {
    !crate::tool::distinct(f, host) && matches_prior(f, host)
}

/// Whether `f` is a verified finding actually written into the ledger (`Confirmed` or `Suspected`,
/// not a duplicate already tracked on an unverified prior).
fn verified_written(f: &Value) -> bool {
    matches!(Tier::of(f), Tier::Confirmed | Tier::Suspected)
        && f.get(LEDGER_DUP) != Some(&Value::Bool(true))
}

/// Whether `host` is already represented by a verified finding in `settled` or a record in `aside`.
fn superseded(settled: &[Value], aside: &[Value], host: &Value) -> bool {
    settled
        .iter()
        .filter(|f| verified_written(f))
        .chain(aside)
        .any(|f| found_again(f, host))
}

/// Whether a settled finding lost at least one verifier vote to an off-schema answer.
fn thinned(f: &Value) -> bool {
    f.get("votesDiscarded").and_then(Value::as_u64).unwrap_or(0) > 0
}

/// Whether a reopened `Fate::Reverify` prior should keep its `tier: "skipped"` row in the
/// incomplete link instead of being dropped or downgraded to permanent `unverified`: always before
/// verification finishes (`verifying`), or after verification finishes when its verifier failed to
/// judge it (`Tier::Unverified`) or refuted it only on a thinned panel (`Tier::Refuted` with
/// `votesDiscarded > 0`) and its row was never verified.
fn keep_reverify(
    p: &super::PriorFinding,
    settled: &[Value],
    aside: &[Value],
    verifying: bool,
) -> bool {
    let host = p.row.finding();
    if p.fate != Fate::Reverify || superseded(settled, aside, &host) {
        return false;
    }
    if verifying {
        return true;
    }
    let refuted = settled
        .iter()
        .any(|f| Tier::of(f) == Tier::Refuted && !thinned(f) && found_again(f, &host));
    let inconclusive = settled.iter().any(|f| {
        found_again(f, &host)
            && (Tier::of(f) == Tier::Unverified || (Tier::of(f) == Tier::Refuted && thinned(f)))
    });
    !refuted && p.row.tier == crate::memory::SKIPPED && inconclusive
}

/// The conservative ledger of a run that reached `finish` with an `INCOMPLETE` verdict: closes no
/// prior finding, keeps newly settled findings, preserves `dropped` findings from an incomplete
/// `fresh` run, and keeps reopened `skipped` priors whose verifiers failed (realm @nick/craft,
/// node #993).
#[must_use]
pub(crate) fn finished_ledger(chain: &Chain, settled: &[Value], aside: &[Value]) -> Vec<LedgerRow> {
    ledger(chain, settled, aside, false)
}

/// Whether a settled unverified finding `f` will actually survive into the incomplete ledger
/// (not suppressed by any preserved `Fate::Reverify` prior or any non-superseded dropped row that
/// covers `f`), so it is safe to evict a strictly weaker unverified dropped row in its favor.
fn survives_into_ledger(
    f: &Value,
    chain: &Chain,
    preserved: &[usize],
    settled: &[Value],
    aside: &[Value],
) -> bool {
    Tier::of(f) == Tier::Unverified
        && f.get(LEDGER_DUP) != Some(&Value::Bool(true))
        && !preserved
            .iter()
            .filter_map(|&i| chain.priors.get(i))
            .any(|p| found_again(f, &p.row.finding()))
        && !chain.dropped.iter().any(|other| {
            let oh = other.finding();
            !superseded(settled, aside, &oh)
                && found_again(f, &oh)
                && super::absorb::route_covers(&oh, f)
        })
}

/// Whether a dropped open row `d` stays in an incomplete round's ledger: kept unless superseded by
/// a verified finding or memory record, or unless `d` itself is `unverified` and a surviving
/// unverified re-find in `settled` strictly dominates `d` (`!route_covers(&host, f) &&
/// route_covers(f, &host)`). Mutually incomparable pairs keep both rows so neither's distinct
/// blocking, raise, or verifier-kind guarantees are lost. Confirmed, suspected, and reopened
/// skipped rows are never evicted by an unverified re-find.
fn keep_dropped(
    d: &LedgerRow,
    chain: &Chain,
    preserved: &[usize],
    settled: &[Value],
    aside: &[Value],
) -> bool {
    let host = d.finding();
    if superseded(settled, aside, &host) {
        return false;
    }
    if d.tier != "unverified" {
        return true;
    }
    !settled.iter().any(|f| {
        survives_into_ledger(f, chain, preserved, settled, aside)
            && found_again(f, &host)
            && !super::absorb::route_covers(&host, f)
            && super::absorb::route_covers(f, &host)
    })
}

/// A kept dropped row as carried into the incomplete round's ledger: for an `unverified` dropped
/// row, strips any stale `routedSkip` if a re-found unverified finding lacked `routedSkip: true`.
fn dropped_row(d: &LedgerRow, settled: &[Value]) -> LedgerRow {
    let mut row = d.clone();
    if d.tier == "unverified" {
        let host = d.finding();
        for f in settled
            .iter()
            .filter(|f| Tier::of(f) == Tier::Unverified && found_again(f, &host))
        {
            super::absorb::sync_unverified_marks(&mut row.kept, f);
        }
    }
    row
}

/// The ledger an incomplete round leaves: each prior once, as it came in — open unless its
/// author's word set it aside, a resolved one without the note of an incomplete round —,
/// the carried tombstones, the findings its verifiers settled, and the open findings of the round a
/// new chain dropped that it did not verify again ([`found_again`]); callers add what memory set
/// aside. Reopened `Fate::Reverify` priors keep their `tier: "skipped"` rows when stopped before
/// verification finishes or when their verifier failed to judge them, rather than turning into
/// permanent `unverified` rows.
fn ledger(chain: &Chain, settled: &[Value], aside: &[Value], verifying: bool) -> Vec<LedgerRow> {
    let preserved: Vec<usize> = chain
        .priors
        .iter()
        .enumerate()
        .filter(|(_, p)| keep_reverify(p, settled, aside, verifying))
        .map(|(i, _)| i)
        .collect();
    let (kept_dropped, evicted_dropped): (Vec<&LedgerRow>, Vec<&LedgerRow>) = chain
        .dropped
        .iter()
        .partition(|d| keep_dropped(d, chain, &preserved, settled, aside));
    let mut rows: Vec<LedgerRow> = settled
        .iter()
        .filter(|f| Tier::of(f) != Tier::Refuted)
        .filter(|f| f.get(LEDGER_DUP) != Some(&Value::Bool(true)))
        .filter(|f| {
            Tier::of(f) != Tier::Unverified
                || (!preserved
                    .iter()
                    .filter_map(|&i| chain.priors.get(i))
                    .any(|p| found_again(f, &p.row.finding()))
                    && !kept_dropped.iter().any(|d| {
                        let host = d.finding();
                        found_again(f, &host) && super::absorb::route_covers(&host, f)
                    }))
        })
        .map(|f| {
            let mut row = LedgerRow::open(f);
            // If `f` evicted an unjudged dropped row lacking `routedSkip: true`, strip any
            // light-round `routedSkip: true` from `f` so a later light rescan cannot drop it.
            if evicted_dropped.iter().any(|d| {
                d.tier == "unverified"
                    && found_again(f, &d.finding())
                    && d.kept.get(crate::verify::ROUTED_SKIP) != Some(&Value::Bool(true))
            }) {
                row.kept.remove(crate::verify::ROUTED_SKIP);
            }
            row
        })
        .collect();
    for (i, p) in chain.priors.iter().enumerate() {
        match p.fate {
            Fate::Carried | Fate::Retired | Fate::Deferred | Fate::Covered => {
                rows.push(p.row.clone());
            }
            Fate::Unverified if p.row.author_set_aside() => rows.push(p.row.clone()),
            Fate::Reverify if preserved.contains(&i) => rows.push(LedgerRow {
                disposition: "open".into(),
                why: without_resolved(&p.row.why).to_owned(),
                ..p.row.clone()
            }),
            Fate::SetAside | Fate::Reverify => {}
            Fate::Pending
            | Fate::Resolved
            | Fate::StillOpen
            | Fate::Regressed
            | Fate::Unverified
            | Fate::Cleared => {
                // Never persist an adjudicator downgrade that red-team has not yet verified.
                let row = p.at_stop().row;
                rows.push(LedgerRow {
                    disposition: "open".into(),
                    why: without_resolved(&row.why).to_owned(),
                    ..row
                });
            }
        }
    }
    // A dropped finding this round verified again, or its memory set aside, is this round's.
    rows.extend(kept_dropped.into_iter().map(|d| dropped_row(d, settled)));
    rows.extend(chain.tombstones.iter().cloned());
    rows
}

/// The commit the run's lenses read from, as the run recorded it when it started: the fix commits'
/// start of a re-review, the merge-base of a first `delta` round; empty when they read the whole
/// branch. Never a ref resolved again now, which may have moved since. If `run.context.repo` is
/// unavailable (e.g. a deleted PR worktree), keeps the recorded commit verbatim rather than
/// erasing it so the next round can still resolve it or fail closed.
pub(crate) fn read_from(run: &RunState) -> String {
    let from = match run.context.re_review {
        ReScope::Fixes => run.chain.prior.as_ref().map(|p| p.read_from().to_owned()),
        ReScope::First if run.delta => Some(run.diff.merge_base.clone()),
        ReScope::First | ReScope::Rescan => None,
    };
    let Some(f) = from.filter(|f| !f.is_empty()) else {
        return String::new();
    };
    git::commit_of(Path::new(&run.context.repo), &f).unwrap_or(f)
}

/// Preserves the prior carry-check base when `from` is empty (a re-scan) or differs from it, so
/// the next round's carry-checks never skip changes before an incomplete re-scan stopped. If
/// `run.context.repo` is unavailable (e.g. a deleted PR worktree), keeps `base` verbatim rather
/// than dropping it so the next round can still resolve it or fail closed if it was pruned.
pub(crate) fn carry_from(run: &RunState, from: &str) -> String {
    let Some(base) = run
        .chain
        .prior
        .as_ref()
        .and_then(super::PriorRun::carry_from)
        .filter(|b| !b.is_empty())
    else {
        return String::new();
    };
    let commit =
        git::commit_of(Path::new(&run.context.repo), base).unwrap_or_else(|| base.to_owned());
    if from == commit {
        String::new()
    } else {
        commit
    }
}

/// The commit the finished `run`'s carry-checks compared with, when one of them gave no answer: the
/// next round asks it again from there, not from the head this run read, past the change it was
/// asked of (realm @nick/craft, node #1059). Empty when every one answered.
pub(crate) fn unanswered_from(run: &RunState) -> String {
    let left = run.chain.priors.iter().any(|p| p.fate == Fate::Carried);
    if left {
        carry_from(run, &run.diff.head)
    } else {
        String::new()
    }
}

/// Whether the run leaves its branch's next round no ledger, however it ends: no lens read the head
/// of one its gate was red on, so that round builds on the last one that was read. Its report counts
/// no round for it either (`report::rereview`).
pub(crate) fn leaves_no_ledger(run: &RunState) -> bool {
    run.gate.exit().is_some()
}

/// Files the incomplete round link of the run `run` in `dir`; nothing for a run on no branch, a
/// nested one, a red-gated one ([`leaves_no_ledger`]), or a finished one — whose own link, if it
/// files one, stands. Every caller holds the run's lock, so a finish cannot land between.
///
/// # Errors
/// When the link cannot be written.
pub fn file(dir: &Path, run: &RunState) -> std::io::Result<()> {
    let c = &run.chain;
    let Some(branch) = c.branch.as_ref().filter(|_| !c.nested) else {
        return Ok(());
    };
    if run.phase == Phase::Done || leaves_no_ledger(run) {
        return Ok(());
    }
    // The findings as the INCOMPLETE report shows them: what its verifiers judged and what its
    // lenses found that none judged yet, as a stopped run's report settles them.
    let mut shown = run.clone();
    crate::verify::stood(&mut shown);
    // And what its memory set aside — a finding it settled and a record then took out of
    // `settled` —, as a finished round's ledger carries it: the memory's row alone.
    let aside = shown.memory.set_aside.clone();
    shown.settled.retain(|f| !holds(&aside, f));
    let verifying = matches!(
        run.phase,
        Phase::Lenses | Phase::Seam | Phase::Dedup | Phase::Verify
    ) && run.critic.stage == Stage::Before;
    let mut rows = ledger(c, &shown.settled, &aside, verifying);
    rows.extend(shown.memory.ledger_rows());
    let mut record = chain::record(&c.repo, branch, &run.diff.head, c.round, rows);
    record.scope.clone_from(&c.scope);
    record.started_at_ms = c.started_at_ms;
    record.incomplete = true;
    record.from = read_from(run);
    record.carry_from = carry_from(run, &record.from);
    record.covered = chain::Covered::before(run);
    record.owed = c.still_owes(run.context.re_review, false);
    record.not_carried = named_only(c);
    chain::file_record(dir, &record)
}

/// What an incomplete link keeps of the findings its run named without carrying: their whole
/// summary when it kept none of their rows — a round a rewrite left off `HEAD`'s history, or what
/// a restart marker kept —, so the round after it names them again (realm @nick/craft, node #1059).
/// When it keeps the rows (a `fresh` run past a round on the history), the next round judges
/// them, and only what that round itself still kept named, its `earlier`, travels as a name.
pub(crate) fn named_only(c: &super::Chain) -> Option<super::NotCarried> {
    let n = c.not_carried.clone()?;
    if c.dropped.is_empty() {
        Some(n)
    } else {
        n.earlier.map(|e| *e)
    }
}

/// Files the incomplete round link of the run in `dir` from its saved state: why not, when the
/// link could not be written or an existing state could not be loaded. Only a missing state file
/// (`NotFound`) means there is no run to link.
#[must_use]
pub fn file_saved(dir: &Path) -> Option<String> {
    let run = match crate::state::load(dir) {
        Ok(run) => run,
        Err(StateError::Unreadable { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            return None;
        }
        Err(e) => return Some(format!("{NOT_LEFT}: {e}")),
    };
    file(dir, &run).err().map(|e| format!("{NOT_LEFT}: {e}"))
}

#[cfg(test)]
mod tests;
