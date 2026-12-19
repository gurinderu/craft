//! Whether the memory a lens read under moved between two rounds (realm @nick/craft, node #89).
//! Each round's read keeps every record of its memory ([`crate::read::Read::memory`]) and the
//! records over each file, each known by the store's own ids ([`Held::keys`]) — a derived id is
//! only a label. The rule is one, by those keys, over every record either round held:
//!
//! - one the store holds out of force now — stale, withdrawn, superseded or answered, by this
//!   round's recall (`Ground::out_of_force`) — keeps every read;
//! - one both rounds held keeps every read when it was edited — its kind, scope, lenses, deferral or
//!   text changed, or its date moved to on or after the prior round's day, or to none —, or when
//!   the launcher passed it in one round and not the other;
//! - one only one round held keeps every read when the launcher passed it — a passed list is no
//!   model's answer, so its change is real —, or when it is this round's and dated on or after the
//!   prior round's day, or names none: it may be new;
//! - and one both rounds held keeps the read of a file it reached in one round and not the other.
//!
//! A round whose recall did not read the store — it died, a query failed, the store was cut short
//! or could not be reached — keeps every read: its memory is unknown, not empty.
//!
//! What is left is the recall's noise: a record recalled in one round and simply absent from the
//! other's recall, unchanged wherever it appears, or dated before the prior round in its copy.
//! A text edit keeps the read though the lenses judge by a record's kind, scope and lenses: its
//! title or reason is what a lens weighs a set-aside against, and the recall copies text verbatim,
//! so a text that moved is taken as an edit. A record out of force that neither round's memory
//! held reached no lens in either: it moves nothing.

use std::collections::BTreeSet;

use crate::read::{Held, Read, ReadFile};

/// Why the memory over `f` moved since the prior read `pf`, the prior round's read `before` and
/// this one's `now`, this round's recall naming the ids `out_of_force`; `None` when it did not. A
/// prior read that kept no memory of its round (an earlier craft) is judged by the records' digest.
pub(super) fn moved(
    (f, pf): (&ReadFile, &ReadFile),
    (before, now): (&Read, &Read),
    out_of_force: &BTreeSet<&str>,
) -> Option<String> {
    // A round whose recall did not read the store holds a memory no record names: unknown.
    if !before.memory_unread.is_empty() || !now.memory_unread.is_empty() {
        return Some("a round's memory recall did not read the store".to_owned());
    }
    let (Some(prior), Some(here)) = (before.memory.as_deref(), now.memory.as_deref()) else {
        return (f.memory != pf.memory).then(|| "the memory records over it changed".to_owned());
    };
    whole((prior, here), &before.at, out_of_force).or_else(|| reach(f, pf, (prior, here)))
}

/// Why a record of either round's memory, `prior` or `here`, keeps every read of this round.
fn whole(
    (prior, here): (&[Held], &[Held]),
    prior_at: &str,
    out_of_force: &BTreeSet<&str>,
) -> Option<String> {
    let out = |r: &Held| {
        r.keys()
            .chain([r.id.as_str()])
            .any(|k| out_of_force.contains(k))
    };
    if let Some(r) = prior.iter().chain(here).find(|r| out(r)) {
        return Some(format!("memory record {} is out of force now", r.label()));
    }
    for r in here {
        let why = match prior.iter().find(|p| p.same(r)) {
            Some(p) => edited(p, r, prior_at),
            None if r.passed => Some(format!(
                "memory record {} is passed now and was not held before",
                r.label()
            )),
            None => new_since(r, prior_at),
        };
        if why.is_some() {
            return why;
        }
    }
    prior
        .iter()
        .find(|p| p.passed && !here.iter().any(|r| r.same(p)))
        .map(|p| {
            format!(
                "memory record {} was passed to the prior round and is not held now",
                p.label()
            )
        })
}

/// Why a record both rounds held reached `f` in one round and not the other.
fn reach(f: &ReadFile, pf: &ReadFile, (prior, here): (&[Held], &[Held])) -> Option<String> {
    let onto = f
        .records
        .iter()
        .find(|r| !pf.records.iter().any(|p| p.same(r)) && prior.iter().any(|p| p.same(r)));
    if let Some(r) = onto {
        return Some(format!("memory record {} now reaches it", r.label()));
    }
    pf.records
        .iter()
        .find(|p| !f.records.iter().any(|r| r.same(p)) && here.iter().any(|r| r.same(p)))
        .map(|p| format!("memory record {} no longer reaches it", p.label()))
}

/// Why `r`, a record only this round held, may be new since the day `prior_at`; `None` when it is
/// dated before it — recall noise.
fn new_since(r: &Held, prior_at: &str) -> Option<String> {
    match crate::memory::calendar_day(&r.when) {
        Some(day) if day.as_str() < prior_at => None,
        Some(day) => Some(format!(
            "memory record {} is dated {day}, not before the prior round",
            r.label()
        )),
        None => Some(format!("memory record {} names no date", r.label())),
    }
}

/// Why `now`, a record the prior round held as `before`, was edited since the day `prior_at`: its
/// kind, scope, lenses, deferral or text changed, the launcher passed it in one round only, or its
/// date moved to on or after that day, or to none; `None` when it was not — a date moved to before
/// that day is a copy, recall noise.
fn edited(before: &Held, now: &Held, prior_at: &str) -> Option<String> {
    let label = now.label();
    let what = |h: &Held| (h.kind.clone(), h.scope.clone(), h.lens.clone(), h.deferred);
    if what(now) != what(before) {
        return Some(format!(
            "memory record {label} changed its kind, scope, lenses or deferral"
        ));
    }
    if now.text != before.text {
        return Some(format!("memory record {label} changed its text"));
    }
    if now.passed != before.passed {
        return Some(format!(
            "memory record {label} was passed in one round and recalled in the other"
        ));
    }
    let day = crate::memory::calendar_day(&now.when);
    if day == crate::memory::calendar_day(&before.when) {
        return None;
    }
    match day {
        Some(day) if day.as_str() < prior_at => None,
        Some(day) => Some(format!(
            "memory record {label} is re-dated {day}, not before the prior round"
        )),
        None => Some(format!("memory record {label} no longer names a date")),
    }
}

#[cfg(test)]
#[path = "memory_tests.rs"]
mod tests;
