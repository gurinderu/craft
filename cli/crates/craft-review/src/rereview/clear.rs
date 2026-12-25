//! Retiring stale `Fate::Unverified` priors once their originating lens(es) re-read the file
//! cleanly without re-reporting them.
//!
//! A Low or Info finding routed past verification (`Route::Skip`) is never checked against the
//! code and therefore gets no adjudicator on later rounds. Without an exit transition, once its
//! file is fixed or re-read cleanly, it would stay `Carried unverified` forever until `--fresh` or
//! a memory record. When a finished, non-INCOMPLETE round runs every originating lens of such a
//! prior cleanly over its file and the finding is not re-reported, the prior becomes
//! [`Fate::Cleared`]: dropped from the next round's ledger (neither carried `open` nor written as
//! a fake verified `closed` tombstone) and no longer printed as `Carried unverified`.

use super::{Chain, Fate, PriorFinding};
use crate::anchor;
use crate::profile::Profile;
use crate::read::Read;
use crate::state::RunState;
use crate::tool;
use crate::verify::{self, Route};

/// Whether `lens` ran cleanly over `file` in `read`: at least one entry of `lens` covers `file`
/// (and its profile actually reads `file` under `lens`, e.g. excluding prose/data files for
/// per-file `general` lenses), and every such entry completed cleanly (`complete == true`).
fn lens_read_cleanly(read: &Read, profiles: &[Profile], lens: &str, file: &str) -> bool {
    let mut entries = read
        .entries
        .iter()
        .filter(|e| {
            e.lens == lens
                && e.files.iter().any(|f| f.path == file)
                && profiles
                    .iter()
                    .find(|pr| pr.id == e.profile)
                    .is_none_or(|pr| pr.reads_file(&e.lens, file))
        })
        .peekable();
    entries.peek().is_some() && entries.all(|e| e.complete)
}

/// Whether `p` at index `index` in `chain` is a stale unverified prior that may be cleared.
fn clearable(
    chain: &Chain,
    index: usize,
    p: &PriorFinding,
    read: &Read,
    profiles: &[Profile],
    top: &str,
    light: bool,
) -> bool {
    if p.fate != Fate::Unverified || p.row.author_set_aside() || chain.tracked.contains(&index) {
        return false;
    }
    let finding = p.row.finding();
    if tool::is_tool_finding(&finding) || verify::route_in(&finding, light) != Route::Skip {
        return false;
    }
    let Some(file) = anchor::within(&p.row.file, top) else {
        return false;
    };
    let lenses = verify::lenses(&finding);
    !lenses.is_empty()
        && lenses
            .iter()
            .all(|lens| lens_read_cleanly(read, profiles, lens, &file))
}

/// Retires each stale `Fate::Unverified` prior of `run` whose originating lens(es) ran cleanly
/// over its file in `read` without re-reporting it. Callers invoke this only on a finished,
/// non-INCOMPLETE run. Runs started below the repository's top (`!run.context.top.is_empty()`) are
/// left alone, since a prior row's relative path may name another file than the repo-root path
/// `read` records.
pub(crate) fn clear_unverified(run: &mut RunState, read: &Read, profiles: &[Profile]) {
    if run.chain.prior.is_none()
        || run.chain.unchanged.is_some()
        || run.exit.is_some()
        || !run.context.top.is_empty()
    {
        return;
    }
    let top = run.context.top();
    let light = run.light;
    let to_clear: Vec<usize> = run
        .chain
        .priors
        .iter()
        .enumerate()
        .filter(|(i, p)| clearable(&run.chain, *i, p, read, profiles, top, light))
        .map(|(i, _)| i)
        .collect();
    for i in to_clear {
        if let Some(p) = run.chain.priors.get_mut(i) {
            p.fate = Fate::Cleared;
        }
    }
}

#[cfg(test)]
mod tests;
