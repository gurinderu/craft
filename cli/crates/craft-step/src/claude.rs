//! The Claude Code Workflow driver's part of the step protocol (realm @nick/craft, node #841): the
//! binary hands each task a launch plan ([`plan`]) and the driver hands back what it saw of each
//! run ([`observed`]); what that means — the degraded notes, the tasks abandoned at their deadline,
//! the agents that could not launch — is decided here ([`derive`]) and remembered in the run
//! ([`memo`]), so the driver keeps no policy of its own. The native host driver (`craft <kind>
//! run`) plans for itself and never reads this.

pub mod args;
pub mod derive;
pub mod lock;
pub mod memo;
pub mod observed;
pub mod plan;
pub mod plugin;
pub mod words;

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use crate::handoff::HandoffError;
use crate::noted;
use observed::{Got, Observed};

/// Why the driver's observations could not be kept.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    /// A note step waited past its bound: what holds the run that long is the round's submit,
    /// which carries the observations the note would have kept.
    #[error(
        "a submit held the run past this note's wait ({0}); it carries the round's observations itself, so they are lost only if the Workflow is cut before it lands"
    )]
    SubmitHeld(std::io::Error),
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

/// The run's lock for a note step, waited for as [`lock::hold`] waits; a wait past its bound is
/// said as the submit holding the run, which carries the note's observations itself.
///
/// # Errors
/// When the lock cannot be taken, or is held past the wait.
pub fn note_lock(dir: &Path) -> Result<lock::Held, HostError> {
    match lock::hold(dir) {
        Ok(held) => Ok(held),
        Err(HandoffError::Busy { source, .. }) => Err(HostError::SubmitHeld(source)),
        Err(e) => Err(HostError::Handoff(e)),
    }
}

/// A round's `observed` and `degraded` notes set aside in the run, each in a file of its own, with
/// no lock on it: the driver's submit found another process holding the run, which may forget
/// what it keeps as its step ends. The next step that takes observations or notes under the lock
/// takes them; observations it cannot read set a note saying so aside. The paths it wrote.
///
/// # Errors
/// When a file cannot be written.
pub fn set_aside(
    dir: &Path,
    observed: Option<&str>,
    degraded: &[String],
) -> Result<Vec<PathBuf>, HostError> {
    let (given, unread) = read(observed);
    let mut wrote = Vec::new();
    if let Some(round) = given.filter(|r| !r.tasks.is_empty()) {
        wrote.push(observed::set_aside(dir, &round)?);
    }
    let notes: Vec<String> = unread.into_iter().chain(degraded.iter().cloned()).collect();
    wrote.extend(noted::set_aside(dir, &notes)?);
    Ok(wrote)
}

/// The notes the observations the step's snapshot took give (`observed::taken`), each read one for
/// `crate::noted::forget` to remove once a saved state holds them: for a step that takes no
/// observations of its own — the native driver's — so a round set aside is never read as a full
/// one. The caller holds the run's lock and took the snapshot (`crate::aside::snapshot`).
///
/// # Errors
/// As `observed::taken`.
pub(crate) fn aside_notes(dir: &Path) -> Result<Vec<String>, HandoffError> {
    let t = observed::taken(dir, Vec::new())?;
    let derived = if t.any {
        derive::derive(&t.rounds, &memo::load(dir)).notes
    } else {
        Vec::new()
    };
    Ok(aside_said(derived, t.unread))
}

/// The notes a step says of the rounds it took of those set aside: `derived`, what the rounds it
/// read give, then one naming each file it could not read (`observed::Taken::unread`), which waits
/// in the run for the next step.
fn aside_said(mut derived: Vec<String>, unread: Vec<String>) -> Vec<String> {
    derived.extend(unread);
    derived
}

/// A note step: its `observed` laid over what the run kept, the notes they give kept in place of
/// the ones the kept observations gave, beside `degraded` in place of `replaces`, and what the run
/// holds then. The notes are written before the observations, so observations are never kept
/// without the notes they give; observations of a round already submitted came late and are not
/// kept; observations it cannot read add a note saying so, the kept ones standing. The caller
/// holds the run's lock (`_held`, [`note_lock`]), and checks under it that the run still takes
/// notes.
///
/// # Errors
/// When the notes or the observations cannot be written.
pub fn noting(
    _held: &lock::Held,
    dir: &Path,
    observed: Option<&str>,
    degraded: &[String],
    replaces: &[String],
) -> Result<Vec<String>, HostError> {
    crate::aside::snapshot(dir);
    let (given, unread) = read(observed);
    let memo = memo::load(dir);
    let given = given.filter(|g| !memo.is_submitted(g.round));
    let kept = observed::kept(dir);
    let before = derive::derive(&kept, &memo).notes;
    let fresh = given.is_some();
    // Rounds set aside are added last (`observed::taken`): a run neither holds is added, one held
    // with no outcome yet takes the set-aside outcome, and a held outcome is never replaced.
    let aside = observed::taken(dir, observed::merge(kept, given))?;
    let fresh = fresh || aside.any;
    let merged = aside.rounds;
    let mut notes = aside_said(derive::derive(&merged, &memo).notes, aside.unread);
    notes.extend(unread);
    notes.extend_from_slice(degraded);
    let gone = [before.as_slice(), replaces].concat();
    let held = noted::replace(dir, &notes, &gone)?;
    if fresh {
        observed::keep(dir, &merged)?;
        observed::forget_taken(dir);
    }
    Ok(held)
}

/// A submit's `observed` (none from an older driver, or a resume) laid over what the run kept of
/// the round it submits: its notes kept for the submit in place of the ones the kept observations
/// gave, the agents it showed could not launch remembered, the round marked submitted, and the
/// tasks whose deadline fired abandoned — the ones a note kept as well as its own. Observations it
/// cannot read never stop the step: it goes on with what the run kept, and a note says the run
/// may be weaker than it reads. A `resume` is another Workflow session: the agents an earlier one
/// could not launch are tried again, and its rounds count from one.
///
/// The caller holds the run's lock (`_held`) from here until the kind's step has taken the notes
/// and [`submitted`] forgot the observations: a note landing in between would write what the step
/// then forgets.
///
/// # Errors
/// When the notes or the observations cannot be written.
pub fn submitting(
    _held: &lock::Held,
    dir: &Path,
    observed: Option<&str>,
    resume: bool,
) -> Result<Taken, HostError> {
    // The step's one snapshot of what is set aside: one landing later waits for the next step.
    crate::aside::snapshot(dir);
    let (given, unread) = read(observed);
    let mut memo = memo::load(dir);
    let was = memo.clone();
    if resume {
        memo.retired.clear();
    }
    let kept = observed::kept(dir);
    let before = derive::derive(&kept, &memo).notes;
    // Rounds set aside while another held the run are an earlier submit's, kept as a note step's.
    // This submit's own round, the one it counts as submitted: a round set aside — another
    // session's perhaps — never moves the count.
    let own_round = given.as_ref().map(|g| g.round);
    // A resume's own observations are its session's; the kept ones are an earlier session's.
    let own = given.clone().filter(|_| resume);
    // Rounds set aside are added last (`observed::taken`): a run neither holds is added, one held
    // with no outcome yet takes the set-aside outcome, and a held outcome is never replaced.
    let aside = observed::taken(dir, observed::merge(kept, given))?;
    let merged = aside.rounds;
    let abandoned = deadlines(&merged);
    let d = derive::derive(&merged, &memo);
    let notes: Vec<String> = aside_said(d.notes.clone(), aside.unread)
        .into_iter()
        .chain(unread)
        .collect();
    noted::replace(dir, &notes, &before)?;
    observed::keep(dir, &merged)?;
    observed::forget_taken(dir);
    let (retired, retired_log) = if resume {
        let mine = own.map_or_default(|o| derive::derive(&[o], &memo));
        (mine.retired, mine.retired_log)
    } else {
        (d.retired, d.retired_log)
    };
    memo.retired.extend(retired);
    memo.last_failure = d.last_failure;
    memo.submitted_round = if resume {
        None
    } else {
        own_round.into_iter().chain(memo.submitted_round).max()
    };
    let mut log = d.log;
    log.extend(retired_log);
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

/// The tasks whose deadline fired in `rounds` and that no run answered, each once: a task that
/// answered on any agent is never abandoned by another agent's deadline — a round set aside by
/// another session may hold one beside the answer the run holds — so its answer is read (realm
/// @nick/craft, node #897).
fn deadlines(rounds: &[Observed]) -> Vec<String> {
    let events = || rounds.iter().flat_map(|r| &r.tasks);
    let answered = |id: &str| events().any(|e| e.id == id && e.got == Some(Got::Answered));
    let mut out: Vec<String> = Vec::new();
    for e in events().filter(|e| e.got == Some(Got::Deadline)) {
        if !out.contains(&e.id) && !answered(&e.id) {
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
