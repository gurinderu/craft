//! The triage on the step protocol (realm @nick/craft, nodes #453, #610, #616): `start` opens a
//! run and hands out its first tasks, `submit` takes their answers and hands out what comes next,
//! `status` says where it stands. The finished step names the plan and the record, written beside
//! the state with their keys in the engine's order, and — when the run records — what filing the
//! record in the store did.

mod advance;
mod answer;
mod answers;
mod aside;
mod filing;
mod finished;
mod halt;
mod open;
mod outcome;
mod refuse;
mod status;

use std::path::Path;

use craft_review::filing::Writer;
use craft_step::stop::Told;
use craft_step::{Aside, Hold, noted, take};
use serde_json::{Map, Value, json};

use crate::TriageError;
use crate::run::Phase;
use crate::state::{self, Task, TriageState};

use advance::advance;
use aside::set_aside;

pub use answer::with_answer;
pub use filing::{landed, own_identity};
pub use halt::Said;
pub use open::{StartOptions, check_start, start};
pub use outcome::{Outcome, outcome};
pub use status::status;

/// Takes the answers to the pending tasks of the run in `dir` — from their files, or `given` by
/// task id — with what the host `said` of them, and hands out what comes next; `w` files the record
/// of a run that records once it ends. A stopped run goes on by a submit without `--limit`, its
/// held tasks handed out again; a finished one only by `--resume`, to file a record that did not
/// land ([`halt`]).
///
/// # Errors
/// When the run is done, a given answer names no pending task, or the state or a file cannot be
/// read or written.
pub fn submit(
    dir: &Path,
    given: Option<&Map<String, Value>>,
    said: &Said<'_>,
    w: &dyn Writer,
) -> Result<Value, TriageError> {
    submit_told(dir, given, said, None, w)
}

/// [`submit`] of a resume `told` which command drives the run now, kept in the save that commits
/// its step, never by one that takes nothing (realm @nick/craft, node #947).
///
/// # Errors
/// As [`submit`].
pub fn submit_told(
    dir: &Path,
    given: Option<&Map<String, Value>>,
    said: &Said<'_>,
    told: Option<&Told>,
    w: &dyn Writer,
) -> Result<Value, TriageError> {
    taken(dir, given, (said, told), w).map(answer::with_answer)
}

/// [`submit_told`] before the Workflow's answer is worded on what it prints.
fn taken(
    dir: &Path,
    given: Option<&Map<String, Value>>,
    (said, told): (&Said<'_>, Option<&Told>),
    w: &dyn Writer,
) -> Result<Value, TriageError> {
    let mut s = state::load(dir)?;
    if let Some(told) = told {
        s.args.driven = Some(told.driven.clone());
        s.args.craft_root.clone_from(&told.craft_root);
        take::note(&mut s.notes, told.note.as_slice());
    }
    if s.phase == Phase::Done {
        return halt::finished_again(dir, &mut s, said, w);
    }
    if s.stopped.is_some() && said.limit.is_some() {
        return Ok(halt::stopped(dir, &s));
    }
    // The notes a round left unsubmitted come first, before this submit's (realm @nick/craft,
    // node #752); forgotten only once the state holding them is saved.
    take::note(&mut s.degraded, &noted::kept(dir)?);
    take::note(&mut s.degraded, said.degraded);
    if let Some(id) = take::unknown(&s.tasks, given) {
        return Err(TriageError::UnknownTask(id.clone()));
    }
    let mut aside = Aside::default();
    let before = craft_step::ledger::pending_ids(&s.tasks);
    take::abandon(dir, &mut s.tasks, said.abandoned, &mut aside)?;
    // A stopped run goes on: given no answers, its held tasks are handed out again, none counted.
    let was_stopped = s.stopped.take().is_some();
    let limit = if was_stopped && given.is_none() {
        None
    } else {
        let hold = Hold::of(said.limit.is_some(), said.resume);
        take::take_pending(dir, &mut s.tasks, given, hold, &mut aside)?;
        take::name_host_errors(&mut s.tasks, said.host_errors);
        said.limit
    };
    // Each task this submit settled, in the run's task ledger (realm @nick/craft, node #892).
    let key = |f: &serde_json::Value| craft_review::rounds::key(f);
    if let Some(note) = craft_step::ledger::record(dir, &before, &s.tasks, &key) {
        take::note(&mut s.notes, &[note]);
    }
    let next = step(dir, &mut s, aside, limit, w)?;
    noted::forget(dir);
    Ok(next)
}

/// Moves the run on when none of its tasks is pending, saves it, sets the refused answers aside,
/// and says what comes next. On the host's `limit` the run moves on as far as its answers carry
/// it and stops where it still needs agents, as the review stops after moving on; one its answers
/// finish ends. A finished run files its record first, so a record that did not land leads its
/// plan.
fn step(
    dir: &Path,
    s: &mut TriageState,
    aside: Aside,
    limit: Option<&str>,
    w: &dyn Writer,
) -> Result<Value, TriageError> {
    // The step moves the run on: the save that commits it clears a recovery's stop mark.
    s.recovered_stop = None;
    advance::refresh(s)?;
    let finished = if s.tasks.iter().any(Task::pending) {
        None
    } else {
        advance(s)?
    };
    if let (Some(text), None) = (limit, &finished) {
        halt::on_limit(s, text);
    }
    let plan = finished
        .map(|done| finished::end(dir, s, &done, w))
        .transpose()?;
    craft_step::handoff::write_pending(dir, &s.tasks, |t| Ok::<_, TriageError>(t.prompt_text()))?;
    state::save(dir, s)?;
    set_aside(dir, s, aside)?;
    if s.stopped.is_some() {
        return Ok(halt::stopped(dir, s));
    }
    if let Some(plan) = plan {
        return finished::step(dir, &plan, s);
    }
    let mut out = craft_step::wire::pending_step(dir, &s.tasks)?;
    if let Some(o) = out.as_object_mut() {
        o.insert("phase".into(), json!(s.phase));
        o.insert("repo".into(), json!(s.cwd.display().to_string()));
    }
    finished::said(&mut out, s);
    Ok(out)
}

#[cfg(test)]
mod tests;
