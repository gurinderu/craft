//! The audit on the step protocol (realm @nick/craft, nodes #453, #588): `start` scouts the project,
//! runs its mechanical gate once (realm @nick/craft, node #759) and hands out the lens agents its
//! first pass buys — none over a red gate, which ends it Block —, `submit` takes their answers and
//! hands out the verifiers, then ends with the report and the record; `status` says where it
//! stands. A stopped run goes on by a submit without `--limit`; a finished one by `--resume`, which
//! opens a pass over the files left unread and the findings whose verifier died, or files again a
//! record that did not land.

mod advance;
mod aside;
mod filing;
mod finish;
mod gate;
mod halt;
mod open;
mod status;

use std::path::Path;

use craft_review::filing::Writer;
use craft_step::{Aside, Hold, noted, take};
use serde_json::{Map, Value, json};

use crate::AuditError;
use crate::state::{self, AuditState, Phase, Task};

pub use filing::{landed, own_identity};
pub use finish::{finished_path, record_path, report_path, unread_path, unverified_path};
pub use gate::GATE_BUDGET;
pub use halt::Said;
pub use open::{StartOptions, check_start, start, start_watched};
pub use status::status;

/// Takes the answers to the pending tasks of the run in `dir` — from their files, or `given` by
/// task id — with what the host `said` of them, and hands out what comes next; `w` files the
/// record of a run that records once a pass ends.
///
/// # Errors
/// When the run is done with nothing to resume, a given answer names no pending task, or the
/// state or a file cannot be read or written.
pub fn submit(
    dir: &Path,
    given: Option<&Map<String, Value>>,
    said: &Said<'_>,
    w: &dyn Writer,
) -> Result<Value, AuditError> {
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
    told: Option<&craft_step::stop::Told>,
    w: &dyn Writer,
) -> Result<Value, AuditError> {
    let mut s = state::load(dir)?;
    if let Some(told) = told {
        s.args.driven = Some(told.driven.clone());
        take::note(&mut s.notes, told.note.as_slice());
    }
    // The installation moved since the start: what is handed out from now on is bound to the one
    // this invocation runs (realm @nick/craft, #714).
    let moved = crate::prompts::root::rehome(&mut s, said.craft_root);
    let ctx = crate::prompts::context(&s);
    for task in s.tasks.iter_mut().filter(|t| t.pending()) {
        // A state written before installed rubrics were bound must not bypass their check.
        if task.marks.rubric_files.is_empty() && task.marks.rubric_missing.is_empty() {
            crate::prompts::rubric::rebind(&ctx, task);
        }
    }
    if s.gate_cut {
        return Err(AuditError::GateCut(dir.to_owned()));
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
        return Err(AuditError::UnknownTask(id.clone()));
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
    if moved {
        crate::prompts::root::rebind(&mut s)?;
    }
    // Each task this submit settled, in the run's task ledger (realm @nick/craft, node #892): after
    // the rebind, which fails a task the moved installation can no longer render.
    let key = |f: &serde_json::Value| craft_review::rounds::key(f);
    if let Some(note) = craft_step::ledger::record(dir, &before, &s.tasks, &key) {
        take::note(&mut s.notes, &[note]);
    }
    let next = step(dir, &mut s, aside, limit, w)?;
    noted::forget(dir);
    Ok(next)
}

/// Moves the run on when none of its tasks is pending, saves it, sets the refused answers aside,
/// and says what comes next. On the host's `limit` the run moves on as far as its answers carry it
/// and stops where it still needs agents; a pass its answers finish ends.
fn step(
    dir: &Path,
    s: &mut AuditState,
    aside: Aside,
    limit: Option<&str>,
    w: &dyn Writer,
) -> Result<Value, AuditError> {
    // The step moves the run on: the save that commits it clears a recovery's stop mark.
    s.recovered_stop = None;
    let profiles = crate::scout::profiles()?;
    let finished = !s.tasks.iter().any(Task::pending) && advance::advance(s, &profiles)?;
    if let (Some(text), false) = (limit, finished) {
        halt::on_limit(s, text);
    }
    let done = if finished {
        Some(finish::end(dir, s, &profiles, w)?)
    } else {
        None
    };
    let ctx = crate::prompts::context(s);
    craft_step::handoff::write_pending(dir, &s.tasks, |t| {
        crate::prompts::written(&ctx, t).map_err(AuditError::from)
    })?;
    state::save(dir, s)?;
    aside::set_aside(dir, s, aside)?;
    if s.stopped.is_some() {
        return Ok(halt::stopped(dir, s));
    }
    if let Some(out) = done {
        return Ok(out);
    }
    let mut out = craft_step::wire::pending_step(dir, &s.tasks)?;
    if let Some(o) = out.as_object_mut() {
        o.insert("phase".into(), json!(s.phase));
        o.insert("pass".into(), json!(s.pass));
        o.insert("repo".into(), json!(s.cwd.display().to_string()));
    }
    halt::said(&mut out, s);
    Ok(out)
}

#[cfg(test)]
mod tests;
