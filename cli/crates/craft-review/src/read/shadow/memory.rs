//! Whether the memory over a file moved between two reads of it (realm @nick/craft, node #89). The
//! records a lens is handed come through the recall, a model's answer, which recalls a record in one
//! round and not the next, or copies its date otherwise: that is noise, not a change. A read is
//! kept for memory only when a record over its file is new since the prior read — one that read
//! did not hold, dated on or after the day it started (a day names no hour, so the same day counts)
//! — or when a record that read held is in this round's recall yet no longer over the file:
//! superseded, or no longer in force.

use std::collections::BTreeSet;

use crate::read::{Held, ReadFile};

/// Why the memory over `f` moved since the prior read `pf`, made on the UTC day `prior_at`, this
/// round's recall holding the record ids `recalled`; `None` when it did not. A prior read that kept
/// no day or no records (an earlier craft) is judged by the records' digest instead.
pub(super) fn moved(
    f: &ReadFile,
    pf: &ReadFile,
    prior_at: &str,
    recalled: &BTreeSet<&str>,
) -> Option<String> {
    let legacy = prior_at.is_empty() || (pf.records.is_empty() && !pf.memory.is_empty());
    if legacy {
        return (f.memory != pf.memory).then(|| "the memory records over it changed".to_owned());
    }
    let had = |id: &str| pf.records.iter().any(|r| r.id == id);
    for r in f.records.iter().filter(|r| !had(&r.id)) {
        if let Some(why) = new_since(r, prior_at) {
            return Some(why);
        }
    }
    let has = |id: &str| f.records.iter().any(|r| r.id == id);
    pf.records
        .iter()
        .find(|r| !has(&r.id) && recalled.contains(r.id.as_str()))
        .map(|r| {
            format!(
                "memory record {} over it is superseded or no longer in force",
                r.id
            )
        })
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
