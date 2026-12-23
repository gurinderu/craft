//! The code graph's answer kept per head (realm @nick/craft, node #89): the graph answers within a
//! time budget, so two runs of one head could be handed different consumers lists and metrics.
//! The first run that gets a lasting answer ([`Answer::of`]) keeps it under a key of everything
//! the answer follows from — craft's own program that asked (its version and build), the graph's
//! program, the walk's bounds, the checkout, its head, where its diff starts, its uncommitted
//! changes, its changed files and symbols, whether the numbers were asked — and a later run of the
//! same key takes it as it is, partial too, without asking the graph; a run beside it waits for
//! the one asking under the key's lock and takes what it kept. A key that differs in any of them
//! is another file, never read for this one.

use std::path::Path;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use super::answer::Answer;
use super::graph;
use crate::cancel::Cancel;

mod key;
mod lock;
#[cfg(test)]
mod tests;

pub(crate) use key::there;
pub(super) use key::{Key, key};
use key::{digest, file};

/// The directory beside the profiles the answers are kept in.
pub(super) const DIR: &str = "cbm-answers";
/// The kept answer's format; one of another is not read.
const VERSION: u32 = 1;
/// The directory under the answers that holds each key's lock while a run asks the graph. Its
/// files are empty and never swept: one removed while a run opens it would let two hold the key.
const LOCKS: &str = "locks";
/// How long a kept answer is left before a later keep removes it.
const KEPT_FOR: Duration = Duration::from_hours(30 * 24);

/// One kept answer: its key, so a file is never read for another, and when it was kept.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    version: u32,
    key: Key,
    saved_at_ms: i64,
    answer: Answer,
}

/// The graph's answer for a list, and the report's word on it when it was one kept: the answer a
/// run of the same key kept under `at`'s directory, else `ask`ed and kept there when it lasts and
/// `cancel` has not stopped the run and the checkout still stands as the key says
/// ([`Key::still_at`]). One run of a key asks at a time, under the key's lock: a run beside it
/// waits for it as long as a run can hold the graph ([`graph::held_at_most`] the graph's budget)
/// and takes what it kept, so the first answer kept stands. A lock not had by then asks the graph
/// and keeps nothing.
pub(super) fn answered(
    at: Option<(&Key, &Path)>,
    ask: impl FnOnce() -> (Answer, bool),
    cancel: &Cancel,
) -> (Answer, String) {
    let wait = graph::held_at_most(super::cbm::Cbm::new("").budget);
    answered_within(at, (ask, wait), cancel)
}

/// [`answered`], a run beside waited for `wait`.
pub(super) fn answered_within(
    at: Option<(&Key, &Path)>,
    (ask, wait): (impl FnOnce() -> (Answer, bool), Duration),
    cancel: &Cancel,
) -> (Answer, String) {
    let Some((key, dir)) = at else {
        return (ask().0, String::new());
    };
    if let Some(kept) = taken(dir, key) {
        return kept;
    }
    let held = lock::locked(&dir.join(LOCKS), &digest(key), wait, cancel);
    let kept = taken(dir, key);
    let (answer, word) = kept.unwrap_or_else(|| {
        if cancel.is_cancelled() {
            return (Answer::stopped(), String::new());
        }
        let (mut answer, lasts) = ask();
        // A stopped run's answer is cut by the stop, not by the graph.
        let may = held.is_some() && lasts && !cancel.is_cancelled() && key.still_at(&answer.head);
        // Once kept, it is what a later run gets.
        if may && keep(dir, key, &answer) {
            answer.again = false;
        }
        (answer, String::new())
    });
    drop(held);
    (answer, word)
}

/// The answer kept under `dir` for `key` with the report's word on it.
fn taken(dir: &Path, key: &Key) -> Option<(Answer, String)> {
    load(dir, key).map(|(answer, when)| {
        let word = said(&answer, when);
        (answer, word)
    })
}

/// The answer kept under `dir` for `key` and when it was kept; `None` when there is none, or it
/// does not read as one of this format and this very key.
fn load(dir: &Path, key: &Key) -> Option<(Answer, i64)> {
    let text = std::fs::read_to_string(file(dir, key)).ok()?;
    let e: Entry = serde_json::from_str(&text).ok()?;
    (e.version == VERSION && e.key == *key).then_some((e.answer, e.saved_at_ms))
}

/// Keeps `answer` under `dir` for `key`, written whole or not at all, and removes the answers kept
/// longer than [`KEPT_FOR`]; whether it was. Best effort: an answer that cannot be kept is asked
/// again next run.
fn keep(dir: &Path, key: &Key, answer: &Answer) -> bool {
    let entry = Entry {
        version: VERSION,
        key: key.clone(),
        saved_at_ms: craft_store::time::now_ms(),
        answer: answer.clone(),
    };
    let Ok(text) = serde_json::to_string(&entry) else {
        return false;
    };
    if craft_store::home_dir::create_dir_all(dir).is_err() {
        return false;
    }
    let path = file(dir, key);
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let kept = std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &path).is_ok();
    if !kept {
        drop(std::fs::remove_file(&tmp));
    }
    prune(dir);
    kept
}

/// Removes the files under `dir` last written longer than [`KEPT_FOR`] ago.
fn prune(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| now.duration_since(at).ok())
            .is_some_and(|age| age > KEPT_FOR);
        if old {
            drop(std::fs::remove_file(e.path()));
        }
    }
}

/// The report's word on an answer kept at `at` (ms) and taken without asking the graph.
fn said(answer: &Answer, at: i64) -> String {
    let partial = if answer.partial() {
        "; partial as that run left it: what it did not ask or read is named below"
    } else {
        ""
    };
    format!(
        "not asked again: this head's answer was kept at {}, and that answer was taken{partial}",
        craft_store::time::iso(at)
    )
}
