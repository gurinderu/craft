//! The round link a run leaves when it ends INCOMPLETE — stopped on a limit, or stopped by its
//! driver before the binary finished it: the findings it has, marked incomplete, so the branch's
//! next round builds on it rather than silently on an older round (realm @nick/craft, node #982).
//!
//! What it has is held conservatively: no prior is closed by a round that did not finish — one its
//! adjudicator judged resolved stays open, as its red team may never have attacked it — and the next
//! round reads again from where this one's lenses started ([`crate::chain::RoundRecord::from`]), so
//! what it never read, and what its lenses found but no verifier judged, is read again.

use std::path::Path;

use serde_json::Value;

use super::absorb::LEDGER_DUP;
use super::{Chain, Fate};
use crate::absorbed::without_resolved;
use crate::chain;
use crate::git;
use crate::ledger::{LedgerRow, matches_prior};
use crate::prompts::ReScope;
use crate::report::Tier;
use crate::state::{Phase, RunState};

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

/// The ledger an incomplete round leaves: each prior once, as it came in — open unless its
/// author's word set it aside, a resolved one without the note of a round that did not finish —,
/// the carried tombstones, the findings its verifiers settled, and the open findings of the round a
/// new chain dropped that it did not find again ([`found_again`]); [`file`] adds what its memory set aside. A prior
/// the memory set aside is the memory's row, and one sent to the verifiers is this round's finding,
/// as a finished round leaves them ([`super::ledger`]).
fn ledger(chain: &Chain, settled: &[Value], aside: &[Value]) -> Vec<LedgerRow> {
    let mut rows: Vec<LedgerRow> = settled
        .iter()
        .filter(|f| Tier::of(f) != Tier::Refuted)
        .filter(|f| f.get(LEDGER_DUP) != Some(&Value::Bool(true)))
        .map(LedgerRow::open)
        .collect();
    for p in &chain.priors {
        match p.fate {
            Fate::Carried | Fate::Retired | Fate::Deferred | Fate::Covered => {
                rows.push(p.row.clone());
            }
            // Its finding went to this round's findings when it was reopened: settled from them,
            // merged by the dedup, or set aside by the memory, as a finished round leaves it.
            Fate::SetAside | Fate::Reverify => {}
            Fate::Pending
            | Fate::Resolved
            | Fate::StillOpen
            | Fate::Regressed
            | Fate::Unverified => rows.push(LedgerRow {
                disposition: "open".into(),
                why: without_resolved(&p.row.why).to_owned(),
                ..p.row.clone()
            }),
        }
    }
    // A dropped finding this round found again, or its memory set aside, is this round's.
    rows.extend(
        chain
            .dropped
            .iter()
            .filter(|d| {
                let host = d.finding();
                !settled.iter().chain(aside).any(|f| found_again(f, &host))
            })
            .cloned(),
    );
    rows.extend(chain.tombstones.iter().cloned());
    rows
}

/// The commit the run's lenses read from, as the run recorded it when it started: the fix commits'
/// start of a re-review, the merge-base of a first `delta` round; empty when they read the whole
/// branch. Never a ref resolved again now, which may have moved since.
fn read_from(run: &RunState) -> String {
    let from = match run.context.re_review {
        ReScope::Fixes => run.chain.prior.as_ref().map(|p| p.read_from().to_owned()),
        ReScope::First if run.delta => Some(run.diff.merge_base.clone()),
        ReScope::First | ReScope::Rescan => None,
    };
    from.and_then(|f| git::commit_of(Path::new(&run.context.repo), &f))
        .unwrap_or_default()
}

/// Files the incomplete round link of the run `run` in `dir`; nothing for a run on no branch, a
/// nested one or a finished one — whose own link, if it files one, stands (a run its red gate ended
/// is finished at its start). Every caller holds the run's lock, so a finish cannot land between.
///
/// # Errors
/// When the link cannot be written.
pub fn file(dir: &Path, run: &RunState) -> std::io::Result<()> {
    let c = &run.chain;
    let Some(branch) = c.branch.as_ref().filter(|_| !c.nested) else {
        return Ok(());
    };
    if run.phase == Phase::Done {
        return Ok(());
    }
    // The findings as the INCOMPLETE report shows them: what its verifiers judged and what its
    // lenses found that none judged yet, as a stopped run's report settles them.
    let mut shown = run.clone();
    crate::verify::stood(&mut shown);
    // And what its memory set aside — a finding it settled and a record then took out of
    // `settled` —, as a finished round's ledger carries it: the memory's row alone, though a stop
    // after the memory emptied `settled` settles it again from the round's findings.
    let aside = shown.memory.set_aside.clone();
    shown.settled.retain(|f| !holds(&aside, f));
    let mut rows = ledger(c, &shown.settled, &aside);
    rows.extend(shown.memory.ledger_rows());
    let mut record = chain::record(&c.repo, branch, &run.diff.head, c.round, rows);
    record.scope.clone_from(&c.scope);
    record.started_at_ms = c.started_at_ms;
    record.incomplete = true;
    record.from = read_from(run);
    chain::file_record(dir, &record)
}

/// Files the incomplete round link of the run in `dir` from its saved state: why not, when the
/// link could not be written. A state this binary cannot load holds no chain to link, and says so
/// through the filing that reads it.
#[must_use]
pub fn file_saved(dir: &Path) -> Option<String> {
    let run = crate::state::load(dir).ok()?;
    file(dir, &run).err().map(|e| format!("{NOT_LEFT}: {e}"))
}

#[cfg(test)]
mod tests;
