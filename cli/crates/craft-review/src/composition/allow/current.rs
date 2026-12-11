//! The composition a repository runs today, written as an allowed list (realm @nick/craft, node
//! #899): every name a list may hold for the profiles the repository's tracked files take — each
//! lens of the roster and the floors, `[lenses]` states aside (a list leaves them to apply, so a
//! listed lens turned off runs as it ran without a list when the run asks for it itself), the
//! contract lens of a profile with units, and the reviewers discovery picks. And the lenses craft
//! added since a list was written, and the reviewers the repository added (node #916), which it
//! cuts unless named.

use std::path::Path;

use super::{CONTRACT, EXTRA};
use crate::coverage;
use crate::profile::Profile;

/// Every name a list may hold for `profile`, in its order: its roster, its floors, and its contract
/// lens when it has units ([`super::names::refused`] allows exactly these).
#[must_use]
pub fn names_of(profile: &Profile) -> Vec<String> {
    let contract = profile.units.as_ref().map(|_| CONTRACT);
    profile
        .lenses
        .iter()
        .chain(&profile.floor_lenses)
        .map(|l| l.id.as_str())
        .chain(contract)
        .map(|l| format!("{}:{l}", profile.id))
        .collect()
}

/// Every name a list may hold over `profiles`, the repository's own reviewers aside: the roster a
/// list is written from.
#[must_use]
pub fn roster(profiles: &[Profile]) -> Vec<String> {
    profiles.iter().flat_map(names_of).collect()
}

/// The profiles of `profiles` some change of `files` may be reviewed by, in their order: whichever
/// a file is assigned to as a change touching an operator step and as one that does not
/// ([`coverage::assign_change`]: its prose goes to the profile taking the rest).
#[must_use]
pub fn taken<'a>(files: &[String], profiles: &'a [Profile]) -> Vec<&'a Profile> {
    let mut at: Vec<usize> = [true, false]
        .into_iter()
        .flat_map(|steps| coverage::assign_change(files, profiles, &move |_| steps))
        .map(|(i, _)| i)
        .collect();
    at.sort_unstable();
    at.dedup();
    at.into_iter().filter_map(|i| profiles.get(i)).collect()
}

/// The composition of a repository holding `files`, whose own reviewers discovery picks are
/// `reviewers`: every name a list may hold for the profiles its files take, then each reviewer as
/// `extra:<agent>`.
#[must_use]
pub fn current(files: &[String], profiles: &[Profile], reviewers: &[String]) -> Vec<String> {
    taken(files, profiles)
        .into_iter()
        .flat_map(names_of)
        .chain(reviewer_entries(reviewers))
        .collect()
}

/// The repository's own reviewers `agents` as a list names them, each `extra:<agent>`.
#[must_use]
pub fn reviewer_entries(agents: &[String]) -> Vec<String> {
    agents.iter().map(|a| format!("{EXTRA}:{a}")).collect()
}

/// The composition of the repository at `top` today ([`current`]): its tracked files, and the
/// reviewers discovery picks among its agent files, as a review started in it would.
///
/// # Errors
/// When git cannot list the tracked files.
pub fn of_repo(top: &Path, profiles: &[Profile]) -> Result<Vec<String>, crate::git::GitError> {
    let listed = crate::git::git_bytes(top, &["ls-files", "-z"])?;
    let files: Vec<String> = listed
        .split(|b| *b == 0)
        .filter(|f| !f.is_empty())
        .map(|f| String::from_utf8_lossy(f).into_owned())
        .collect();
    let reviewers = crate::extra::chosen(crate::extra::declared(top, top).as_deref()).agents;
    Ok(current(&files, profiles, &reviewers))
}

/// Of `names`, those neither `roster` — what craft offered when the list was written, or the
/// reviewers the repository had then — nor `listed` holds: what was added since, which the list
/// cuts.
#[must_use]
pub fn new_since(names: &[String], roster: &[String], listed: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|n| !roster.contains(n) && !listed.contains(n))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests;
