//! Where a run joins its branch's chain: the prior round it builds on and what its lenses review.

use std::collections::BTreeSet;
use std::path::Path;

use super::branch::{self, Lookup};
use super::{Chain, Fate, PriorFinding, PriorRun};
use crate::chain::{self, Prior};
use crate::error::Error;
use crate::git::{self, Diff, GitError};
use crate::ledger::LedgerRow;
use crate::memory;
use crate::prompts::ReScope;
use crate::step::StepError;

/// The prior round's rows: tombstones apart, every other row a prior finding with its starting fate.
/// `quiet` names, by their place in `ledger`, the `deferred` rows whose deferral may be carried
/// without an adjudicator ([`quiet_deferrals`]) and the `covered` rows whose cover may be
/// ([`super::covered::quiet`]).
pub(super) fn take_ledger(chain: &mut Chain, ledger: Vec<LedgerRow>, quiet: &BTreeSet<usize>) {
    for (i, row) in ledger.into_iter().enumerate() {
        let fate = match row.disposition.as_str() {
            "closed" => {
                chain.tombstones.push(row);
                continue;
            }
            // The unverified tier is taken out first, whatever the row's disposition, as
            // `carryUnverifiedPriors` does: nothing checked it, so there is nothing to adjudicate or
            // carry-check, and it is carried forward unverified.
            _ if row.tier == "unverified" => Fate::Unverified,
            // Only the author's dismissals are carry-checked, as `isSettledPrior` settles them.
            "rejected" | "justified" => Fate::Carried,
            // A `deferred` row whose deferral is quiet — it names its question, it is not Critical or
            // High, and the code of its question's scope is unchanged since its anchor — is carried as
            // Known and deferred, as the engine's carry-check carries it; whether its question still
            // holds is settled once the memory is recalled (`hold_deferrals`).
            "deferred" if quiet.contains(&i) => Fate::Deferred,
            // A `covered` row whose rule's verdict may be reused ([`super::covered::quiet`]) waits
            // for the recall, with no adjudicator (realm @nick/craft, node #847).
            "covered" if quiet.contains(&i) => Fate::Covered,
            // Everything else is adjudicated and counted by its answer: `open`; a `deferred` row with
            // no deferral, Critical or High, whose code changed since its question's anchor or whose
            // anchor git cannot find (the engine adjudicates it once its carry-check sees the
            // change); a disposition this CLI does not know.
            _ => Fate::Pending,
        };
        chain.priors.push(PriorFinding {
            row,
            fate,
            located: false,
            contradicts: None,
        });
    }
}

/// The places in `ledger` of the `deferred` rows that may be carried without an adjudicator: each
/// carries a deferral, it is not Critical or High, and the memory's scope check finds its
/// question's scope — in a row written before the deferral carried one, its file, the whole tree
/// when it names none — unchanged since the deferral's anchor, the working tree
/// included: its commit, else the merge of a pull request it links, else its date, as the memory
/// sets a finding aside by (realm @nick/craft, node #680). One check over all of them.
fn quiet_deferrals(cwd: &Path, ledger: &[LedgerRow]) -> BTreeSet<usize> {
    let mut places = Vec::new();
    let mut rows = Vec::new();
    for (i, row) in ledger.iter().enumerate() {
        let severe = matches!(row.severity.to_lowercase().as_str(), "critical" | "high");
        let Some(d) = row
            .deferral
            .as_ref()
            .filter(|_| row.disposition == "deferred" && !severe)
        else {
            continue;
        };
        let file = if row.file.is_empty() {
            "."
        } else {
            row.file.as_str()
        };
        places.push(i);
        rows.push((d, file));
    }
    let unchanged = memory::unchanged_deferrals(cwd, &rows);
    places
        .into_iter()
        .zip(unchanged)
        .filter_map(|(i, quiet)| quiet.then_some(i))
        .collect()
}

/// How a run asks to join its branch's chain.
#[derive(Debug, Clone, Copy, Default)]
pub struct Asked {
    /// A new chain (`fresh`) — unless a `delta` from a round's head continues that round's.
    pub fresh: bool,
    /// Only the commits since `base` (`delta`).
    pub delta: bool,
    /// A parent engine launched the run, which stays out of the chain.
    pub nested: bool,
}

/// Builds `chain` on the prior round found: its number, whether it re-scans, its findings, and
/// what an incomplete prior left unread.
fn join(cwd: &Path, chain: &mut Chain, prior: Prior, full_every: u32) {
    let Prior {
        dir,
        record,
        joined,
    } = prior;
    chain.round = record.round.saturating_add(1);
    if chain::periodic_rescan(chain.round, full_every) {
        chain.rescan = Some(format!(
            "every {full_every}th round (fullEvery={full_every}) reviews the whole diff again, so a defect an earlier round missed in code no fix touched is found"
        ));
    }
    let mut since = String::new();
    if record.incomplete {
        if !record.from.is_empty() && git::is_ancestor(cwd, &record.from) {
            since.clone_from(&record.from);
        } else {
            chain.rescan.get_or_insert_with(|| {
                "the prior round ended INCOMPLETE over the whole branch, so the whole diff is read again".into()
            });
        }
    }
    let mut quiet = quiet_deferrals(cwd, &record.ledger);
    quiet.extend(super::covered::quiet(cwd, &record.head, &record.ledger));
    chain.prior = Some(PriorRun {
        dir: dir.display().to_string(),
        round: record.round,
        head: record.head,
        joined,
        incomplete: record.incomplete,
        since,
    });
    take_ledger(chain, record.ledger, &quiet);
}

/// The chain of the run about to start in `cwd`: its key, its round and the prior round it builds
/// on under `runs`, unless `fresh` asks for a new chain or the run is `nested` (a parent engine
/// launched it, so it stays out of the chain). `base` is the branch's own base, `scope` the
/// directory of the change the run reviews (`None`, the whole change); on a detached `HEAD`,
/// `lookup` asks gh for the pull request whose branch keys the chain ([`branch::resolve`]). With
/// the chain comes a note for the report when a given pull request's head went unchecked. A
/// `fresh` delta whose base is a round's head continues that round's chain, and a `fresh` run that
/// starts its own names the open findings of the newest round it leaves behind (realm
/// @nick/craft, node #982).
///
/// # Errors
/// When `cwd`'s git directory cannot be read, or a given pull request's head is not `HEAD`
/// ([`StepError::PrHead`]).
pub fn begin(
    cwd: &Path,
    runs: &Path,
    asked: Asked,
    full_every: u32,
    base: &str,
    scope: Option<&str>,
    lookup: Lookup<'_>,
) -> Result<(Chain, Option<String>), Error> {
    let Asked {
        fresh,
        delta,
        nested,
    } = asked;
    // A nested run stays out of the chain, so gh is not asked for one.
    let gh = lookup.gh.filter(|_| !nested);
    let mut resolved = branch::resolve(cwd, &Lookup { gh, ..lookup }).map_err(StepError::PrHead)?;
    let mut chain = Chain {
        repo: git::common_dir(cwd)?,
        branch: resolved.name.clone(),
        branch_from: resolved.from.clone(),
        pr: resolved.pr,
        release: resolved.release,
        scope: scope.unwrap_or_default().to_owned(),
        round: 1,
        base: base.to_owned(),
        nested,
        started_at_ms: chain::now_ms(),
        ..Chain::default()
    };
    let key = (
        chain.repo.as_str(),
        chain.branch.as_deref(),
        chain.scope.as_str(),
    );
    let found = if nested {
        Err(chain::Unchained::Nested)
    } else {
        let from = delta.then(|| git::commit_of(cwd, base)).flatten();
        chain::locate(runs, cwd, key, fresh, from.as_deref())
    };
    match found {
        Err(why) => {
            if let (chain::Unchained::Fresh, Some(branch)) = (why, key.1) {
                let key = chain::Key {
                    repo: key.0,
                    branch,
                    scope: key.2,
                };
                chain.not_carried = super::dropped::of(runs, cwd, key);
            }
            chain.unchained = Some(branch::unchained(why, &resolved));
        }
        Ok(prior) => join(cwd, &mut chain, prior, full_every),
    }
    Ok((chain, resolved.note.take()))
}

/// What the run's lenses review: the branch's diff on a first review or a re-scan, else the fix
/// commits since the prior round's head — the whole diff again when nothing changed since it.
///
/// # Errors
/// When the diff from the prior head cannot be read.
pub fn scope(cwd: &Path, chain: &mut Chain, branch: Diff) -> Result<(Diff, ReScope), GitError> {
    let Some(prior) = chain.prior.as_ref() else {
        return Ok((branch, ReScope::First));
    };
    if chain.rescan.is_some() {
        return Ok((branch, ReScope::Rescan));
    }
    let scope = Some(chain.scope.as_str()).filter(|s| !s.is_empty());
    let delta = git::read_diff(cwd, Some(prior.read_from()), scope)?;
    if delta.files.is_empty() {
        chain.rescan = Some("nothing changed since the prior round's head, so there were no fix commits to review on their own".into());
        return Ok((branch, ReScope::Rescan));
    }
    Ok((delta, ReScope::Fixes))
}

#[cfg(test)]
mod tests;
