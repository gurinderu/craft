//! One check per lens and part of the change (realm @nick/craft, node #845): each profile still
//! plans and sends its own dispatches — its scout, allowed list, rounds and limits decide for its
//! files —, and the dispatches different profiles make in one round of one lens over one part are
//! one task. A lens is one only when the same profile declared it for each — one inherited or
//! refined from the general profile, never one a profile replaced or declared itself under a shared
//! id (the SQL profile's `sql-queries`) —, and a part is one when it is each profile's whole part,
//! or a directory slice of the same key; a unit batch is never shared.

use super::Dispatch;
use crate::agent::{AgentKind, Model};
use crate::profile::Profile;

/// The dispatches of a round as checks, in the order their first dispatch came: each a dispatch,
/// with those of other profiles it shares a lens and a part with.
pub(super) fn checks(all: Vec<Dispatch<'_>>) -> Vec<Vec<Dispatch<'_>>> {
    let mut out: Vec<Vec<Dispatch<'_>>> = Vec::new();
    for d in all {
        let shared = out.iter_mut().find(|check| {
            check.first().is_some_and(|f| joins(f, &d))
                && check.iter().all(|m| m.profile.id != d.profile.id)
        });
        match shared {
            Some(check) => check.push(d),
            None => out.push(vec![d]),
        }
    }
    out
}

/// Whether `a` and `b` are one check: one lens of one declaring profile over one shareable part,
/// read from one commit.
fn joins(a: &Dispatch<'_>, b: &Dispatch<'_>) -> bool {
    let start = |d: &Dispatch<'_>| d.start.as_ref().map(|s| s.commit.clone());
    a.lens == b.lens
        && declared(a) == declared(b)
        && part(a).is_some()
        && part(a) == part(b)
        && start(a) == start(b)
}

/// The profile that declared the dispatch's lens.
fn declared<'a>(d: &Dispatch<'a>) -> &'a str {
    declared_by(d.profile, d.lens)
}

/// The profile that declared `profile`'s `lens`; `profile` itself when the lens says none.
pub(crate) fn declared_by<'a>(profile: &'a Profile, lens: &str) -> &'a str {
    profile
        .lens(lens)
        .and_then(|l| l.base.as_deref())
        .unwrap_or(&profile.id)
}

/// A part of the change one check may judge for several profiles.
#[derive(Debug, PartialEq, Eq)]
enum Shared<'d> {
    /// Each profile's whole part.
    Whole,
    /// A directory slice of this key.
    Directory(&'d str),
}

/// The part a dispatch judges, as checks share it; `None` for a unit batch, which no other
/// profile's dispatch shares.
fn part<'d>(d: &'d Dispatch<'_>) -> Option<Shared<'d>> {
    match &d.slice {
        None => Some(Shared::Whole),
        Some((_, s)) if s.units.is_empty() => Some(Shared::Directory(&s.key)),
        Some(_) => None,
    }
}

/// The strongest of `models`, Opus when none is given.
pub(crate) fn strongest(models: impl Iterator<Item = Model>) -> Model {
    let rank = |m: &Model| match m {
        Model::Opus => 0,
        Model::Sonnet => 1,
        Model::Haiku => 2,
    };
    models.min_by_key(rank).unwrap_or(Model::Opus)
}

/// The agent every one of `agents` names, `None` — the host's — when they differ.
pub(crate) fn shared_agent(
    mut agents: impl Iterator<Item = Option<AgentKind>>,
) -> Option<AgentKind> {
    let first = agents.next()?;
    agents.all(|a| a == first).then_some(first).flatten()
}

#[cfg(test)]
mod tests;
