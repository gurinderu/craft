//! Retiring stale `Fate::Unverified` priors once their originating lens(es) re-read the file
//! cleanly over the whole branch without re-reporting them.
//!
//! A Low or Info finding routed past verification (`Route::Skip`) is never checked against the
//! code and therefore gets no adjudicator on later rounds. Without an exit transition, once its
//! file is fixed or re-read cleanly, it would stay `Carried unverified` forever until `--fresh` or
//! a memory record. When a clean whole-branch rescan (`ReScope::Rescan`, unnarrowed `since`) runs
//! every originating lens of such a prior cleanly over its file and the finding is not re-reported,
//! the prior becomes [`Fate::Cleared`]: dropped from the next round's ledger (neither carried
//! `open` nor written as a fake verified `closed` tombstone) and no longer printed as `Carried
//! unverified`.
//!
//! Runs inside `phases/memory.rs:settle` right after [`super::absorb_tracked`] and before memory
//! decisions/rules apply, so stale unverified priors are retired rather than wedged into
//! `Fate::SetAside`. If the run later turns `INCOMPLETE` or stops on a limit, [`restore_cleared`]
//! returns every `Fate::Cleared` prior to `Fate::Unverified`.

use serde_json::Value;

use super::{Chain, Fate, PriorFinding, Tracked};
use crate::anchor;
use crate::profile::Profile;
use crate::prompts::ReScope;
use crate::read;
use crate::state::RunState;
use crate::tool;
use crate::verify::{self, Route};

/// Whether `lens` ran cleanly and unnarrowed over `file` in `run`: at least one entry of `lens`
/// covers `file` (and its profile is known and actually reads `file` under `lens`, e.g. excluding
/// prose/data files for per-file `general` lenses), and every such entry completed with no hole
/// and no narrowed start (`since.is_empty()`).
fn lens_read_cleanly(run: &RunState, profiles: &[Profile], lens: &str, file: &str) -> bool {
    let mut entries = run
        .read
        .entries
        .iter()
        .filter(|e| {
            e.lens == lens
                && e.files.iter().any(|f| f.path == file)
                && profiles
                    .iter()
                    .find(|pr| pr.id == e.profile)
                    .is_some_and(|pr| pr.reads_file(&e.lens, file))
        })
        .peekable();
    entries.peek().is_some() && entries.all(|e| read::entry_complete(run, e) && e.since.is_empty())
}

/// Whether `p` in `run.chain` is a stale unverified prior that may be cleared.
fn clearable(
    run: &RunState,
    p: &PriorFinding,
    profiles: &[Profile],
    tracked: &Tracked,
    prior_incomplete: bool,
) -> bool {
    if p.fate != Fate::Unverified || p.row.author_set_aside() {
        return false;
    }
    let finding = p.row.finding();
    // Never retire an unverified prior that was owed verification (`verifyOwed: true`, e.g. a
    // failed-verifier or pre-verify-stopped Medium/High finding even after `finalize_in` caps its
    // severity to Low). For full-depth verifiable Lows (`SAF-001`, failure-path must-fix Lows,
    // complexity-metric Lows), require an explicit `routedSkip: true` stamp from a finished prior
    // round (`route_light = !prior_incomplete && routed_skip`). Plain Lows/Infos (`route_in(...,
    // false) == Route::Skip`) without `verifyOwed` retire cleanly even after a pre-verify stop.
    let routed_skip = finding.get(verify::ROUTED_SKIP) == Some(&Value::Bool(true));
    let verify_owed = finding.get(verify::VERIFY_OWED) == Some(&Value::Bool(true));
    let route_light = !prior_incomplete && routed_skip;
    if tracked.holds(&finding)
        || tool::is_tool_finding(&finding)
        || verify_owed
        || verify::route_in(&finding, route_light) != Route::Skip
    {
        return false;
    }
    let Some(file) = anchor::within(&p.row.file, run.context.top()) else {
        return false;
    };
    let lenses = verify::lenses(&finding);
    !lenses.is_empty()
        && lenses
            .iter()
            .all(|lens| lens_read_cleanly(run, profiles, lens, &file))
}

/// Retires each stale `Fate::Unverified` prior of `run` whose originating lens(es) ran cleanly and
/// unnarrowed over its file in a whole-branch rescan (`ReScope::Rescan`) without re-reporting it.
/// Does nothing when required work failed (`!run.not_run.is_empty()`) or when started below the
/// repository's top (`!run.context.top.is_empty()`), since a prior row's relative path may name
/// another file than the repo-root path `run.read` records.
pub fn clear_unverified(run: &mut RunState, profiles: &[Profile], tracked: &Tracked) {
    let Some(prior) = &run.chain.prior else {
        return;
    };
    if run.context.re_review != ReScope::Rescan
        || run.chain.unchanged.is_some()
        || run.exit.is_some()
        || !run.not_run.is_empty()
        || !run.context.top.is_empty()
    {
        return;
    }
    let prior_incomplete = prior.incomplete;
    let to_clear: Vec<usize> = run
        .chain
        .priors
        .iter()
        .enumerate()
        .filter(|(_, p)| clearable(run, p, profiles, tracked, prior_incomplete))
        .map(|(i, _)| i)
        .collect();
    for i in to_clear {
        if let Some(p) = run.chain.priors.get_mut(i) {
            p.fate = Fate::Cleared;
        }
    }
}

/// Restores every `Fate::Cleared` prior back to `Fate::Unverified` (used when a run stops or ends
/// `INCOMPLETE` after `clear_unverified` ran).
pub fn restore_cleared(chain: &mut Chain) {
    for p in &mut chain.priors {
        if p.fate == Fate::Cleared {
            p.fate = Fate::Unverified;
        }
    }
}

#[cfg(test)]
mod tests;
