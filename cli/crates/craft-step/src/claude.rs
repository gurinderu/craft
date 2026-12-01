//! The Claude Code Workflow driver's part of the step protocol (realm @nick/craft, node #841): the
//! binary hands each task a launch plan ([`plan`]) and the driver hands back what it saw of each
//! run ([`observed`]); what that means — the degraded notes, the tasks abandoned at their deadline,
//! the agents that could not launch — is decided here ([`derive`]) and remembered in the run
//! ([`memo`]), so the driver keeps no policy of its own. The native host driver (`craft <kind>
//! run`) plans for itself and never reads this.

pub mod derive;
pub mod memo;
pub mod observed;
pub mod plan;
pub mod words;

use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::handoff::HandoffError;
use crate::noted;
use observed::{Got, Observed};

/// Why the driver's observations could not be kept.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error(transparent)]
    Handoff(#[from] HandoffError),
}

/// What a submit's observations come to before the run takes its answers.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// The tasks whose deadline fired: each fails at once and is not handed out again.
    pub abandoned: Vec<String>,
    /// The lines the driver logs.
    pub log: Vec<String>,
}

/// Each pending task of the printed `step` of the run in `dir` given its plan, and the lines the
/// driver is to log beside them (`hostLog`, after `log`); `fresh`, a run's first step, which
/// remembers nothing of a directory's earlier use. The step is already in the run, so a memo
/// that cannot be saved never fails it: the line saying so is logged and returned.
pub fn planned(dir: &Path, step: &mut Value, fresh: bool, mut log: Vec<String>) -> Option<String> {
    if fresh {
        observed::forget(dir);
    }
    let mut memo = if fresh {
        memo::Memo::default()
    } else {
        memo::load(dir)
    };
    let before = memo.clone();
    let tasks = step.get_mut("tasks").and_then(Value::as_array_mut);
    for task in tasks.into_iter().flatten() {
        let p = plan::plan(task, |a| memo.is_retired(a));
        if let Some(token) = p.instead_of.as_deref().filter(|t| !plan::is_shipped(t))
            && !memo.unshipped.iter().any(|u| u == token)
        {
            log.push(words::unshipped_once(token));
            memo.unshipped.push(token.to_owned());
        }
        if let Some(t) = task.as_object_mut() {
            t.insert("plan".into(), json!(p));
        }
    }
    let unsaved = (fresh || memo != before)
        .then(|| saved(dir, &memo))
        .flatten();
    log.extend(unsaved.clone());
    if !log.is_empty()
        && let Some(o) = step.as_object_mut()
    {
        o.insert("hostLog".into(), json!(log));
    }
    unsaved
}

/// Saves `memo` as the run's; the line saying it could not be, if it could not. What the memo
/// holds only spares the run a costlier try, so losing it never stops one.
fn saved(dir: &Path, memo: &memo::Memo) -> Option<String> {
    memo::save(dir, memo)
        .err()
        .map(|e| words::memo_unsaved(&memo::file(dir), &e))
}

/// A note step's `observed` laid over what the run kept: the notes they give and the ones the
/// kept observations gave before, for the caller to keep in their place. Observations it cannot
/// read add a note saying so, the kept ones standing.
///
/// # Errors
/// When the observations cannot be kept.
pub fn noting(dir: &Path, observed: &str) -> Result<(Vec<String>, Vec<String>), HostError> {
    let (given, unread) = read(Some(observed));
    let memo = memo::load(dir);
    let kept = observed::kept(dir);
    let before = derive::derive(&kept, &memo).notes;
    let merged = observed::merge(kept, given);
    observed::keep(dir, &merged)?;
    let mut notes = derive::derive(&merged, &memo).notes;
    notes.extend(unread);
    Ok((notes, before))
}

/// A submit's `observed` (none from an older driver, or a resume) laid over what the run kept:
/// its notes kept for the submit in place of the ones the kept observations gave, the agents it
/// showed could not launch remembered, and the tasks its deadlines abandoned. Observations it
/// cannot read never stop the step: it goes on with what the run kept, and a note says the run
/// may be weaker than it reads.
///
/// # Errors
/// When the notes or the observations cannot be written.
pub fn submitting(dir: &Path, observed: Option<&str>) -> Result<Taken, HostError> {
    let (given, unread) = read(observed);
    let abandoned = given.as_ref().map(deadlines).unwrap_or_default();
    let mut memo = memo::load(dir);
    let kept = observed::kept(dir);
    let before = derive::derive(&kept, &memo).notes;
    let merged = observed::merge(kept, given);
    let d = derive::derive(&merged, &memo);
    let notes: Vec<String> = d.notes.iter().cloned().chain(unread).collect();
    noted::replace(dir, &notes, &before)?;
    observed::keep(dir, &merged)?;
    let was = memo.clone();
    memo.retired.extend(d.retired);
    memo.last_failure = d.last_failure;
    let mut log = d.log;
    if memo != was {
        log.extend(saved(dir, &memo));
    }
    Ok(Taken { abandoned, log })
}

/// The observations a submit took, forgotten once the run holds what they came to.
pub fn submitted(dir: &Path) {
    observed::forget(dir);
}

/// The driver's observations, as `--observed` carries them, or the note saying they could not be
/// read: a line the driver cut or garbled (realm @nick/craft, node #841) costs the run what they
/// would have said, never the step.
fn read(text: Option<&str>) -> (Option<Observed>, Option<String>) {
    match text.map(serde_json::from_str::<Observed>) {
        None => (None, None),
        Some(Ok(o)) => (Some(o), None),
        Some(Err(e)) => (None, Some(words::unread(&e))),
    }
}

/// The tasks whose deadline fired, each once.
fn deadlines(o: &Observed) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in o.tasks.iter().filter(|e| e.got == Some(Got::Deadline)) {
        if !out.contains(&e.id) {
            out.push(e.id.clone());
        }
    }
    out
}

/// Writes `value` to `path` whole: a temporary file renamed over it.
pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), HandoffError> {
    let text = format!("{}\n", serde_json::to_string_pretty(value)?);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|source| HandoffError::Unwritable {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, path).map_err(|source| HandoffError::Unwritable {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests;
