//! Which names a reviewer's allowed list may hold (realm @nick/craft, node #844): a `profile:lens`
//! of craft's profiles, the contract lens of a profile with units, or one of the repository's own
//! reviewers as `extra:<agent>` — each once.

use super::super::{Refused, split};
use super::{CONTRACT, EXTRA};
use crate::profile::Profile;

/// The first entry of `names` that is not a `profile:lens` of `profiles` (a floor lens counts), or
/// named twice.
///
/// # Errors
/// That entry, and why.
pub fn check(names: &[String], profiles: &[Profile]) -> Result<(), Refused> {
    for (i, name) in names.iter().enumerate() {
        if let Some(why) = refused(name, profiles) {
            return Err(why);
        }
        if names.iter().take(i).any(|n| n == name) {
            return Err(Refused::Twice(name.clone()));
        }
    }
    Ok(())
}

/// Why `name` allows no lens of `profiles`; `None` when it names one.
#[must_use]
pub fn refused(name: &str, profiles: &[Profile]) -> Option<Refused> {
    let Some((profile, lens)) = split(name) else {
        return Some(Refused::NotQualified(name.to_owned()));
    };
    let known = if profile == EXTRA {
        crate::extra::agent_type_form(lens)
    } else {
        profiles.iter().any(|p| {
            p.id == profile && (p.lens(lens).is_some() || (lens == CONTRACT && p.units.is_some()))
        })
    };
    (!known).then(|| Refused::NoSuchLens(name.to_owned()))
}

#[cfg(test)]
mod tests;
