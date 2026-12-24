//! Opening a run: its directory, where it reviews, the change it reads, and the refusal of a delta
//! round over the whole branch.

use std::path::{Path, PathBuf};

use super::{StartOptions, StepError};
use crate::Error;
use crate::git;
use crate::handoff;
use crate::prompts::ReScope;
use crate::rereview;
use crate::state;

/// Where the run reviews: craft's own worktree of the pull request given, with the line naming
/// it, when `cwd`'s `HEAD` does not hold its head and the run is no nested one (realm
/// `@nick/craft`, node #517); else `cwd`.
pub(super) fn pr_worktree(
    cwd: PathBuf,
    dir: &Path,
    opts: &StartOptions,
) -> Result<(PathBuf, Option<rereview::branch::Laid>), StepError> {
    if opts.nested {
        return Ok((cwd, None));
    }
    let laid = rereview::branch::checkout(
        &cwd,
        &opts.chain_lookup(dir),
        opts.worktrees.as_deref(),
        opts.runtime.is_none(),
        &opts.cancel,
    )
    .map_err(StepError::PrHead)?;
    Ok((laid.as_ref().map_or(cwd, |l| l.dir.clone()), laid))
}

/// The scope the run reviews (`path`, repository-relative) and the branch's change under it.
pub(super) fn read_change(
    cwd: &Path,
    opts: &StartOptions,
) -> Result<(Option<String>, git::Diff), Error> {
    let scope = match opts.path.as_deref() {
        Some(p) => crate::scope::normalize(&git::toplevel(cwd)?, p).map_err(StepError::from)?,
        None => None,
    };
    let diff = git::warm::read_diff(cwd, opts.base.as_deref(), scope.as_deref(), &opts.cancel)?;
    Ok((scope, diff))
}

/// A delta round whose change starts at or before where the branch leaves origin's default
/// branch — the base given, the default, or a reviewed commit the branch was rewritten under with
/// no chain carried over it ([`crate::chain::rebase`]) and nothing of what was reviewed left on
/// it — is refused before any task (realm @nick/craft, node #523): `diff` is what the round reviews,
/// the fix commits since a prior round's head when `chain` has one, and a refusal says why `chain`
/// was not carried over a rewrite or past a restart marker, when it was not (node #1059). A re-scan
/// has a prior round behind it and is let through, as is a run whose default branch cannot be found,
/// as nothing can be said of it.
pub(super) fn refuse_delta_over_branch(
    cwd: &Path,
    delta: bool,
    re_review: ReScope,
    diff: &git::Diff,
    chain: &rereview::Chain,
) -> Result<(), StepError> {
    if !delta || re_review == ReScope::Rescan {
        return Ok(());
    }
    match git::trunk_point(cwd) {
        Some((trunk, point)) if git::holds(cwd, &point, &diff.merge_base) => {
            Err(StepError::DeltaOverBranch {
                base: diff.base.clone(),
                point,
                trunk,
                uncarried: chain.uncarried.clone(),
            })
        }
        _ => Ok(()),
    }
}

/// The run's change, read from a synthetic base when it is a delta — a `--delta` round's first
/// read, or a re-review's fix commits — and a merge in it brought commits its base lacked
/// ([`git::across`]); a re-scan and a first review read the branch whole, as before.
pub(super) fn across(
    cwd: &Path,
    (delta, re_review): (bool, ReScope),
    diff: git::Diff,
    scope: Option<&str>,
) -> Result<git::Diff, git::GitError> {
    if re_review.is_delta(delta) {
        git::across::read(cwd, diff, scope)
    } else {
        Ok(diff)
    }
}

/// The degraded note of a delta that could not be read from a synthetic base: it holds the commits
/// the merge brought.
pub(super) fn across_note(diff: &git::Diff) -> Option<String> {
    let a = diff.across.as_ref().filter(|a| !a.fallback.is_empty())?;
    Some(format!(
        "the delta could not be read from a synthetic base ({}): it includes every commit the merge {} of {} brought, not only the branch's own change",
        a.fallback, a.merge, a.parent
    ))
}

/// Makes `dir` the new run's: refused when it holds a run, or a task or answer file or degraded
/// notes a host kept that would be read as this run's.
pub(super) fn open_dir(dir: &Path) -> Result<(), StepError> {
    if state::state_path(dir).exists() {
        return Err(StepError::RunExists(dir.to_owned()));
    }
    if let Some(kept) = craft_step::noted::left(dir) {
        return Err(StepError::Leftovers(kept));
    }
    for sub in [handoff::tasks_dir(dir), handoff::answers_dir(dir)] {
        if sub.read_dir().is_ok_and(|mut d| d.next().is_some()) {
            return Err(StepError::Leftovers(sub));
        }
    }
    craft_store::home_dir::create_dir_all(dir).map_err(|source| StepError::NoDir {
        path: dir.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests;
