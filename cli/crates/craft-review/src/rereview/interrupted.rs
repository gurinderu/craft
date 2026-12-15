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
use crate::chain::{self, RoundRecord};
use crate::git;
use crate::ledger::LedgerRow;
use crate::prompts::ReScope;
use crate::report::Tier;
use crate::state::{Phase, RunState};

/// The ledger an incomplete round leaves: each prior as it came in, open unless its author's word
/// set it aside, the carried tombstones, and the findings its verifiers settled.
fn ledger(chain: &Chain, settled: &[Value]) -> Vec<LedgerRow> {
    let mut rows: Vec<LedgerRow> = settled
        .iter()
        .filter(|f| Tier::of(f) != Tier::Refuted)
        .filter(|f| f.get(LEDGER_DUP) != Some(&Value::Bool(true)))
        .map(LedgerRow::open)
        .collect();
    for p in &chain.priors {
        let kept = matches!(
            p.fate,
            Fate::Carried | Fate::Retired | Fate::Deferred | Fate::Covered
        );
        rows.push(if kept {
            p.row.clone()
        } else {
            LedgerRow {
                disposition: "open".into(),
                ..p.row.clone()
            }
        });
    }
    rows.extend(chain.tombstones.iter().cloned());
    rows
}

/// The commit the run's lenses read from, as a commit: the fix commits' start of a re-review, the
/// base of a first `delta` round; empty when they read the whole branch.
fn read_from(run: &RunState) -> String {
    let from = match run.context.re_review {
        ReScope::Fixes => run.chain.prior.as_ref().map(|p| p.read_from().to_owned()),
        ReScope::First if run.delta => Some(run.diff.base.clone()),
        ReScope::First | ReScope::Rescan => None,
    };
    from.and_then(|f| git::commit_of(Path::new(&run.context.repo), &f))
        .unwrap_or_default()
}

/// Whether the run's own link in `dir` is a finished round's, which an incomplete one never
/// replaces.
fn finished_there(dir: &Path) -> bool {
    std::fs::read_to_string(chain::record_path(dir))
        .ok()
        .and_then(|t| serde_json::from_str::<RoundRecord>(&t).ok())
        .is_some_and(|r| !r.incomplete)
}

/// Files the incomplete round link of the run `run` in `dir`; nothing for a run on no branch, a
/// nested one, a finished one, one its red gate ended (no lens read its head), or one whose
/// finished link stands there already.
///
/// # Errors
/// When the link cannot be written.
pub fn file(dir: &Path, run: &RunState) -> std::io::Result<()> {
    let c = &run.chain;
    let Some(branch) = c.branch.as_ref().filter(|_| !c.nested) else {
        return Ok(());
    };
    if run.phase == Phase::Done || run.gate.exit().is_some() || finished_there(dir) {
        return Ok(());
    }
    let mut record = chain::record(
        &c.repo,
        branch,
        &run.diff.head,
        c.round,
        ledger(c, &run.settled),
    );
    record.scope.clone_from(&c.scope);
    record.started_at_ms = c.started_at_ms;
    record.incomplete = true;
    record.from = read_from(run);
    chain::file_record(dir, &record)
}

/// Files the incomplete round link of the run in `dir` from its saved state: why not, when the
/// state cannot be read or the link written. A state that is gone leaves nothing to say.
#[must_use]
pub fn file_saved(dir: &Path) -> Option<String> {
    let run = match crate::state::load(dir) {
        Ok(run) => run,
        Err(crate::state::StateError::Unreadable { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            return None;
        }
        Err(e) => return Some(format!("the round link of this run was not left: {e}")),
    };
    file(dir, &run)
        .err()
        .map(|e| format!("the round link of this run was not left: {e}"))
}

#[cfg(test)]
mod tests;
