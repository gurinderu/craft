//! The stop a triage or an audit ended on as the native loop saw it, filed INCOMPLETE as the
//! review's is (realm @nick/craft, node #946): a stop the loop chose — a host that could not run
//! the tasks, a model the preflight saw refused, the round backstop, a stopping signal past the
//! start — by the run's own filing, as `craft <kind> unfinished --run` files it; a stop the binary
//! kept on the host's limit by the submit that kept it ([`crate::unfinished::stop`]), read here.

use std::path::Path;

use serde_json::{Value, json};

use super::drive::{Driver, Running};
use super::ending::{Caught, Ending};
use super::protocol::Protocol;
use super::refiled::{IN_STORE, NOT_LANDED, read};
use super::stepped::{Short, finished_step, signalled};
use crate::unfinished::Kind;

/// The INCOMPLETE record of the `kind` run in `run` the loop stopped driving, `not_run` saying
/// why, filed under the run's lock as `craft <kind> unfinished --run` files it — one record of that
/// stop, however often it is filed (realm @nick/craft, nodes #684, #946): what did not land; `None`
/// when nothing was filed now — the run files no record, or that stop's was filed already.
pub(crate) fn unfinished(kind: Kind, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
    let lines: Vec<String> = not_run.iter().map(|l| (*l).to_owned()).collect();
    let w = &crate::filing_worker::BoundedWriter;
    let filed = super::lock::locked(run, || {
        crate::unfinished::run::filed(kind, run, &lines, None, w)
    });
    let filed = match filed {
        Ok(filed) => read(&filed),
        Err(e) => return Some(vec![format!("the run record — {e:#}")]),
    };
    (filed.line == IN_STORE || !filed.lost.is_empty()).then_some(filed.lost)
}

/// The stop a run ended on the loop stopped driving it — its cause, or a stopping signal past the
/// start —, filed INCOMPLETE as the review files it ([`super::ending::reviewed`]; realm
/// @nick/craft, node #946), what did not land noted: the answer's line saying what the filing did;
/// `None` for any other ending, and for a run never named.
fn stop_filed<P: Protocol>(d: &Driver<'_, P>, ending: &Ending, r: &mut Running) -> Option<String> {
    let not_run: Vec<String> = match ending {
        Ending::Stopped(_, cause) => {
            let mut lines = crate::unfinished::stopped_lines(*cause);
            lines.extend(r.stop_line.clone());
            lines
        }
        Ending::Signalled(code, Caught::Running) => vec![signalled::<P>(*code, "")],
        Ending::Finished(_)
        | Ending::Signalled(..)
        | Ending::Unrecorded(_)
        | Ending::Refused(..)
        | Ending::Recovered(..)
        | Ending::Busy(_)
        | Ending::NoRun(_)
        | Ending::Declined(..) => return None,
    };
    let run = r.run.clone()?;
    let lines: Vec<&str> = not_run.iter().map(String::as_str).collect();
    let filed = d.proto.unfinished(&run, &lines);
    let line = match &filed {
        Some(lost) if lost.is_empty() => IN_STORE,
        Some(_) => NOT_LANDED,
        None => {
            "No INCOMPLETE record of the stop was filed now: the run files no record, or its stop's record was filed already."
        }
    };
    for lost in filed.into_iter().flatten() {
        r.lost.note_line(lost, &|l| d.log(l));
    }
    Some(line.to_owned())
}

/// What filing the stop a finished `step` names did ([`crate::unfinished::stop`]): its line, what
/// did not land noted in `r`; `""` when the step names no such filing.
pub(crate) fn stop_record<P>(d: &Driver<'_, P>, step: &Value, r: &mut Running) -> String {
    let Some(filed) = step.get(crate::unfinished::stop::FILING) else {
        return String::new();
    };
    let filed = read(filed);
    for lost in filed.lost {
        r.lost.note_line(lost, &|l| d.log(l));
    }
    filed.line
}

/// The stop on the host's limit a recovery found the run held at, filed again in case the submit
/// that kept it never filed it — its response lost before or during that filing — and named in
/// `step` as that submit names it ([`crate::unfinished::stop::FILING`]): the stop's one record,
/// whichever of the two landed it, decided under the run's lock from the state as it stands then,
/// so a run another process moved on since files nothing (realm @nick/craft, node #946).
pub(crate) fn kept_again<P: Protocol>(d: &Driver<'_, P>, run: &Path, step: &mut Value) {
    if crate::unfinished::stop::lines(step).is_none() {
        return;
    }
    let filed = d.proto.kept_stop(run).unwrap_or_else(|| {
        json!({"filed": false, "lost": [], "why": "the run no longer holds that stop, or files no record"})
    });
    if let Some(o) = step.as_object_mut() {
        o.insert(crate::unfinished::stop::FILING.into(), filed);
    }
}

/// The stop on the host's limit the `kind` run in `run` holds now, filed under the run's lock
/// ([`crate::unfinished::stop::filed_held`]): what that did; `None` when it holds none.
pub(crate) fn kept_stop(kind: Kind, run: &Path) -> Option<Value> {
    let w = &crate::filing_worker::BoundedWriter;
    super::lock::locked(run, || {
        Ok(crate::unfinished::stop::filed_held(kind, run, w))
    })
    .unwrap_or_else(|e| Some(json!({"filed": false, "lost": [format!("the run record — {e:#}")]})))
}

/// A native submit's `step` on the `kind` run in `run`, under the hold of its lock the caller
/// took: a `resume` first files the stop on the host's limit the run still holds — the submit that
/// kept it may have died before it filed it —, then a stop on the limit the step keeps is filed
/// (realm @nick/craft, node #946); what either lost is said in the step's telemetry.
///
/// # Errors
/// As `step`.
pub(crate) fn stepped_on(
    (kind, run, resume): (Kind, &Path, bool),
    w: &dyn craft_review::filing::Writer,
    step: impl FnOnce() -> anyhow::Result<Value>,
) -> anyhow::Result<Value> {
    let before = resume
        .then(|| crate::unfinished::stop::filed_held(kind, run, w))
        .flatten();
    let mut next = step()?;
    if let Some(filed) = &before {
        crate::unfinished::stop::noted(&mut next, filed);
    }
    crate::unfinished::stop::filed_on(kind, run, &mut next, w);
    Ok(next)
}

/// [`finished_step`], the stop the loop ended the run on filed first ([`stop_filed`]): what that
/// filing did is the answer's word on the record.
pub(crate) fn ended_step<P: Protocol>(
    d: &Driver<'_, P>,
    ending: Ending,
    r: &mut Running,
) -> Result<Value, Short> {
    let filed = stop_filed(d, &ending, r);
    finished_step::<P>(ending).map_err(|short| Short {
        stop: filed,
        ..short
    })
}

/// `line` said on its own after what comes before it; nothing when it is empty.
pub(crate) fn said_after(line: &str) -> String {
    if line.is_empty() {
        String::new()
    } else {
        format!("\n\n{line}")
    }
}
