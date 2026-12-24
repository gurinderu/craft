//! A chain carried over a rebase (realm @nick/craft, node #1059): when the commits its last round
//! read stand again, one by one and in order, as the first commits of the rewritten branch,
//! the run builds on that round, and the last of those images takes its head's place as where
//! reading starts. A commit stands again when its image makes the same patch by `git patch-id
//! --verbatim`, since the plain id is blind to whitespace, and the very tree git makes by replaying
//! it onto the image's parent: the id alone leaves out where a hunk stands, and the path of a file
//! with no text after a binary one. Anything unmet, git's own failure among it, is no carry, and is
//! named.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Key, Last, Prior, last, newest_of};
use crate::git::{self, GitError, patch};

/// The rebase a chain was carried over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rebased {
    /// The head the chain's last round read, now off `HEAD`'s history.
    pub from: String,
    /// The commit that took its place: the image of that head.
    pub to: String,
    /// Where the rewritten branch leaves its base.
    pub onto: String,
}

/// Which line of commits one stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The commits the chain's last round read.
    Read,
    /// Those of the rewritten branch.
    Rewritten,
}

impl std::fmt::Display for Side {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Read => "the commits that round read",
            Self::Rewritten => "the commits of the rewritten branch",
        })
    }
}

/// Why a chain is not carried over the rewrite of its branch.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    #[error("a `fresh` run its red gate ended has set the chain aside")]
    SetAside,
    #[error("round {0} ended INCOMPLETE")]
    Unfinished(u32),
    #[error("round {0} does not say what the branch's rounds covered")]
    Silent(u32),
    #[error(
        "a round of the branch, up to round {0}, read uncommitted changes, which no commit holds"
    )]
    Dirty(u32),
    #[error("round {round}'s head `{}` is no longer in this repository", short(.head))]
    Gone { round: u32, head: String },
    #[error("where the branch leaves its base is not known")]
    NoPoint,
    #[error("the commits round {0} read do not start where its branch left its base")]
    OffBase(u32),
    #[error(
        "a delta is told from where the branch leaves origin's default branch, and round {round} read it from `{base}`, which is not on origin's default branch; a run without `--delta`, with `--base <that branch>`, can carry it if the reviewed commits were only moved",
        base = short(.base)
    )]
    Stacked { round: u32, base: String },
    #[error("there is a merge among {0}")]
    Merge(Side),
    #[error("round {0} read no commit of the branch")]
    Nothing(u32),
    #[error("the rewritten branch has fewer commits than round {0} read")]
    Fewer(u32),
    #[error("`{}` has no patch to compare (an empty commit)", short(.1))]
    Empty(Side, String),
    #[error("`{}` does not make the patch of `{}`", short(.new), short(.old))]
    Differs { old: String, new: String },
    #[error(
        "`{}` does not make the change of `{}` where that one made it: replaying it gives another tree",
        short(.new), short(.old)
    )]
    Moved { old: String, new: String },
    #[error("`{}` conflicts when replayed onto the parent of `{}`", short(.old), short(.new))]
    Conflicts { old: String, new: String },
    #[error("git could not replay the commits: {0}")]
    Replay(String),
    #[error("git could not compare the commits: {0}")]
    Git(#[from] GitError),
}

/// The first characters of a commit, as a report names it.
fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

/// The round the chain `key` last left under `runs`, to build on over the rewrite that set its
/// head off `cwd`'s history. `base` is the ref the run was given to review against; with `delta`
/// it names only where the last review ended, and the branch's own base is origin's default branch.
///
/// # Errors
/// [`Refused`], the first condition unmet.
pub(crate) fn carry(
    runs: &Path,
    cwd: &Path,
    key: Key<'_>,
    (base, delta): (&str, bool),
) -> Result<(Prior, Rebased), Refused> {
    // Past a restart marker several rounds may stand off the history, none knowing the others.
    let Some(Last::Off(rounds)) = last(runs, cwd, key) else {
        return Err(Refused::SetAside);
    };
    let Ok([prior]) = <[Prior; 1]>::try_from(rounds) else {
        return Err(Refused::SetAside);
    };
    // A marker the rewrite left off the history too still says its run set the chain aside.
    let order = prior.record.order();
    if newest_of(runs, key, |r| r.restart && r.order() >= order).is_some() {
        return Err(Refused::SetAside);
    }
    let trunk = delta.then(|| git::trunk_point(cwd).ok_or(Refused::NoPoint));
    let (trunk, onto) = match trunk.transpose()? {
        Some((trunk, point)) => (Some(trunk), point),
        None => (None, git::merge_base(cwd, base, "HEAD")?),
    };
    let to = image(cwd, &prior, &onto).map_err(|why| match (why, &trunk) {
        (
            why @ (Refused::Differs { .. }
            | Refused::Empty(Side::Rewritten, _)
            | Refused::Merge(Side::Rewritten)),
            Some(trunk),
        ) => stacked(cwd, &prior, trunk).unwrap_or(why),
        (why, _) => why,
    })?;
    let from = prior.record.head.clone();
    Ok((prior, Rebased { from, to, onto }))
}

/// That the chain `key` left rounds under `runs` for a restart marker to set aside: why the run that
/// starts from the marker ([`super::Unchained::Restarted`]) builds on none of them.
pub(crate) fn set_aside(runs: &Path, key: Key<'_>) -> Option<Refused> {
    newest_of(runs, key, |r| !r.restart).map(|_| Refused::SetAside)
}

/// That the branch `prior` read stands on another than `trunk`, whose commits a delta then takes
/// for the branch's own: no commit need have been edited for the first pair to differ, and one with
/// no patch, or a merge, may be the other branch's.
fn stacked(cwd: &Path, prior: &Prior, trunk: &str) -> Option<Refused> {
    let base = &prior.record.covered.as_ref()?.merge_base;
    (!git::holds(cwd, trunk, base)).then(|| Refused::Stacked {
        round: prior.record.round,
        base: base.clone(),
    })
}

/// The image of the head of `prior` among the commits after `onto`.
fn image(cwd: &Path, prior: &Prior, onto: &str) -> Result<String, Refused> {
    let (record, n) = (&prior.record, prior.record.round);
    if record.incomplete {
        return Err(Refused::Unfinished(n));
    }
    let covered = record.covered.as_ref().ok_or(Refused::Silent(n))?;
    if covered.dirty {
        return Err(Refused::Dirty(n));
    }
    let head = &record.head;
    if !git::has_commit(cwd, head) {
        return Err(Refused::Gone {
            round: n,
            head: head.clone(),
        });
    }
    if !git::holds(cwd, head, &covered.merge_base) {
        return Err(Refused::OffBase(n));
    }
    let line =
        |from: &str, to: &str, whose| patch::commits(cwd, from, to)?.ok_or(Refused::Merge(whose));
    let old = line(&covered.merge_base, head, Side::Read)?;
    let new = line(onto, "HEAD", Side::Rewritten)?;
    if new.len() < old.len() {
        return Err(Refused::Fewer(n));
    }
    let pairs: Vec<(&String, &String)> = old.iter().zip(&new).collect();
    let (_, last) = *pairs.last().ok_or(Refused::Nothing(n))?;
    let was = patch::ids(cwd, &covered.merge_base, head)?;
    let now = patch::ids(cwd, onto, last)?;
    for (old, new) in &pairs {
        let of = |ids: &patch::Ids, side, commit: &String| {
            let id = ids.get(commit).cloned();
            id.ok_or_else(|| Refused::Empty(side, commit.clone()))
        };
        if of(&was, Side::Read, old)? != of(&now, Side::Rewritten, new)? {
            return Err(Refused::Differs {
                old: (*old).clone(),
                new: (*new).clone(),
            });
        }
    }
    for (old, new) in &pairs {
        replays(cwd, old, new)?;
    }
    Ok(last.clone())
}

/// That `new` makes the very tree git makes by replaying `old` onto its parent.
fn replays(cwd: &Path, old: &str, new: &str) -> Result<(), Refused> {
    let (old_id, new_id) = (old.to_owned(), new.to_owned());
    let made = git::across::replayed(cwd, old, &format!("{new}^")).map_err(Refused::Replay)?;
    let Some(made) = made else {
        return Err(Refused::Conflicts {
            old: old_id,
            new: new_id,
        });
    };
    let tree = git::git(cwd, &["rev-parse", "--verify", &format!("{new}^{{tree}}")])?;
    if made == tree.trim() {
        return Ok(());
    }
    Err(Refused::Moved {
        old: old_id,
        new: new_id,
    })
}

#[cfg(test)]
mod tests;
