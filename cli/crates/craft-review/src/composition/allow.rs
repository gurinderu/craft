//! The reviewer's allowed lenses (realm @nick/craft, node #844): the profile's `[allowed]` list is
//! the whole composition of an ordinary review. A lens it does not name is off — no security floor,
//! safety lens, always lens, required lens, diff signal, run request or critic adds one back — and
//! the scout chooses among the listed alone. A part the list leaves with no lens is a coverage gap.
//! `--all-lenses` (the release's full review, node #644) reads the list without applying it and
//! names what it would have cut. Without a list the plan is as before. Beside the profiles' lenses
//! a list names the contract lens of a profile with units (`rust:contract`) and the repository's
//! own reviewers, each as `extra:<agent>`.

use serde::{Deserialize, Serialize};

use super::{Refused, split};
use crate::plan::Plan;
use crate::profile::Profile;

/// The lens unit mode runs on each unit a change touches ([`crate::units`]), named in a list as
/// `<profile>:contract` for a profile with units.
pub const CONTRACT: &str = "contract";

/// What the report names unit mode's seam pass by when the list cuts it with the contract lens
/// whose questions it answers ([`crate::units::seam_tasks`]).
pub const SEAM: &str = "seam";

/// What a list names the repository's own reviewers under ([`crate::extra`]): `extra:<agent>`, the
/// `source` their findings carry.
pub const EXTRA: &str = "extra";

/// The list a run applies, each lens qualified by its profile (`rust:tests`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Allowed {
    pub lenses: Vec<String>,
    /// `--all-lenses`: read, not applied.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub widened: bool,
}

/// What the list made of one plan: its profile's listed lenses and those the plan would have run
/// that it cut (under `--all-lenses`, would have cut).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCut {
    pub listed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub widened: bool,
    /// The list left a plan that had lenses with none: its part is a coverage gap, which no critic
    /// or seam coordinator reads either.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub emptied: bool,
}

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

/// Whether `allowed`, applied, names no lens of `profile`'s roster or floors: its part gets no
/// scout and no lens.
#[must_use]
pub fn names_none(allowed: Option<&Allowed>, profile: &Profile) -> bool {
    allowed.is_some_and(|a| {
        !a.widened && !super::of_profile(&a.lenses, &profile.id).any(|l| profile.lens(l).is_some())
    })
}

impl Allowed {
    /// Whether the list allows `profile`'s `lens`, read as applied: `--all-lenses` aside.
    #[must_use]
    pub fn names(&self, profile: &str, lens: &str) -> bool {
        self.lenses
            .iter()
            .any(|n| split(n) == Some((profile, lens)))
    }

    /// Whether `profile`'s `lens` may run: the list names it, or the run is `--all-lenses`.
    #[must_use]
    pub fn admits(&self, profile: &str, lens: &str) -> bool {
        self.widened || self.names(profile, lens)
    }
}

/// Whether `profile`'s `lens` may run under `allowed`, the run's list if it has one.
#[must_use]
pub fn admits(allowed: Option<&Allowed>, profile: &str, lens: &str) -> bool {
    allowed.is_none_or(|a| a.admits(profile, lens))
}

/// Cuts `plan`, the plan of `profile`, to the list: each lens it does not name leaves the plan and
/// every list of what the plan held back, the planned ones named in its `allowed`; under
/// `--all-lenses` only named. `asked`, what the run asked for itself, loses what the list cuts, a
/// note saying so. Returns the notes, and whether a plan that had lenses is left with none.
pub(crate) fn cut(
    plan: &mut Plan,
    allowed: &Allowed,
    profile: &str,
    asked: &mut Vec<String>,
) -> (Vec<String>, bool) {
    let out = |l: &String| !allowed.names(profile, l);
    let had = !plan.lenses.is_empty();
    let listed = super::of_profile(&allowed.lenses, profile)
        .map(str::to_owned)
        .collect();
    let cut = plan.lenses.iter().filter(|l| out(l)).cloned().collect();
    plan.allowed = Some(PlanCut {
        listed,
        cut,
        widened: allowed.widened,
        emptied: false,
    });
    if allowed.widened {
        return (Vec::new(), false);
    }
    let mut notes = Vec::new();
    let refused: Vec<String> = asked.iter().filter(|l| out(l)).cloned().collect();
    if !refused.is_empty() {
        notes.push(format!(
            "the run asks for {profile}'s {} itself, which the reviewer's allowed list does not name: cut, not run",
            refused.join(", ")
        ));
    }
    asked.retain(|l| !out(l));
    for list in [
        &mut plan.lenses,
        &mut plan.metrics_dropped,
        &mut plan.signal_skipped,
        &mut plan.light_skipped,
        &mut plan.data_skipped,
        &mut plan.surface_dropped,
    ] {
        list.retain(|l| !out(l));
    }
    let emptied = had && plan.lenses.is_empty();
    if let Some(a) = plan.allowed.as_mut() {
        a.emptied = emptied;
    }
    (notes, emptied)
}

#[cfg(test)]
mod tests;
