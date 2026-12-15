//! Whether the memory over a file moved between two reads of it (realm @nick/craft, node #89). The
//! records a lens is handed come through the recall, a model's answer, which recalls a record in one
//! round and not the next, or copies its date otherwise: that is noise, not a change. A read is
//! kept for memory when a record over its file is new since the prior read — one that read did not
//! hold, dated on or after the day it started (a day names no hour, so the same day counts) —;
//! when a record both held was edited — its kind, scope, lenses or deferral changed, or its date
//! moved to on or after that day —; or when a record that read held is no longer over the file
//! and this round's recall names it out of force (withdrawn, superseded or stale: [`Gone`]) or
//! still recalls it.

use std::collections::BTreeSet;

use crate::read::{Held, ReadFile};

/// What this round's recall says of the records a prior read held: the ids it recalled (its
/// records' and those their stores know them by), and those it names out of force — its
/// `inactive` and `stale` lists, and every id a recalled record supersedes or answers.
pub(super) struct Gone<'a> {
    pub recalled: BTreeSet<&'a str>,
    pub out_of_force: BTreeSet<&'a str>,
}

/// Why the memory over `f` moved since the prior read `pf`, made on the UTC day `prior_at`, by what
/// this round's recall says (`gone`); `None` when it did not. A prior read that kept no day or no
/// records (an earlier craft) is judged by the records' digest instead.
pub(super) fn moved(
    f: &ReadFile,
    pf: &ReadFile,
    prior_at: &str,
    gone: &Gone<'_>,
) -> Option<String> {
    let legacy = prior_at.is_empty() || (pf.records.is_empty() && !pf.memory.is_empty());
    if legacy {
        return (f.memory != pf.memory).then(|| "the memory records over it changed".to_owned());
    }
    let had = |id: &str| pf.records.iter().find(|r| r.id == id);
    for r in &f.records {
        let why = match had(&r.id) {
            Some(before) => edited(before, r, prior_at),
            None => new_since(r, prior_at),
        };
        if why.is_some() {
            return why;
        }
    }
    let has = |id: &str| f.records.iter().any(|r| r.id == id);
    let left = pf.records.iter().filter(|r| !has(&r.id));
    for r in left {
        if gone.out_of_force.contains(r.id.as_str()) {
            return Some(format!(
                "memory record {} over it is superseded or no longer in force",
                r.id
            ));
        }
        if gone.recalled.contains(r.id.as_str()) {
            return Some(format!("memory record {} no longer reaches it", r.id));
        }
    }
    None
}

/// Why `r`, a record the prior read did not hold, may be new since the day `prior_at`; `None` when
/// it is dated before it — recall noise.
fn new_since(r: &Held, prior_at: &str) -> Option<String> {
    match crate::memory::calendar_day(&r.when) {
        Some(day) if day.as_str() < prior_at => None,
        Some(day) => Some(format!(
            "memory record {} over it is dated {day}, not before the prior read",
            r.id
        )),
        None => Some(format!("memory record {} over it names no date", r.id)),
    }
}

/// Why `now`, a record the prior read held as `before`, was edited since the day `prior_at`: its
/// kind, scope, lenses or deferral changed, or its date moved to on or after that day, or to none;
/// `None` when it was not — a date moved to before that day is a copy, recall noise.
fn edited(before: &Held, now: &Held, prior_at: &str) -> Option<String> {
    let what = (&now.kind, &now.scope, &now.lens, now.deferred);
    if what != (&before.kind, &before.scope, &before.lens, before.deferred) {
        return Some(format!(
            "memory record {} over it changed its kind, scope, lenses or deferral",
            now.id
        ));
    }
    let day = crate::memory::calendar_day(&now.when);
    if day == crate::memory::calendar_day(&before.when) {
        return None;
    }
    match day {
        Some(day) if day.as_str() < prior_at => None,
        Some(day) => Some(format!(
            "memory record {} over it is re-dated {day}, not before the prior read",
            now.id
        )),
        None => Some(format!(
            "memory record {} over it no longer names a date",
            now.id
        )),
    }
}
