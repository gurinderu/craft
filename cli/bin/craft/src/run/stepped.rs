//! What the kinds that end in files the session reads — the triage's plan, the audit's report —
//! share around the loop (realm @nick/craft, nodes #588, #616): a stop on disk ends the loop as
//! the binary's last word, a stop says to resume with this command, and a step whose response was
//! lost is recovered from the binary's `status`, never answered by review's fallback writer.
use std::path::Path;

use serde_json::Value;

use super::drive::{Driver, Running, is_done};
use super::ending::{Answer, Caught, Ending};
use super::protocol::{Lifecycle, Protocol, Said};
use super::report::{said_section, text};

const LOST: &str = "the step whose response was lost";

/// A finished step, or the stop the binary keeps — which a held run's `status` says beside
/// `done: false`.
pub(crate) fn terminal(step: &Value) -> bool {
    is_done(step) || step.get("stopped").is_some_and(Value::is_object)
}

/// How a stop says to resume the run: this command on it.
pub(crate) fn hint(again: &str) -> String {
    format!("To resume it: {again}.")
}

/// What a kind says of its finished `status` when a step's response was lost: whether a
/// `--resume` files again a record that did not land, and nothing more; and whether the run still
/// leaves work a resume would hand out — the lost step's error then explains why it was not done.
pub(crate) struct Recovery {
    pub(crate) refiles: fn(&Value) -> bool,
    pub(crate) leaves_work: fn(&Value) -> bool,
}

/// Recovers the authoritative terminal state of the run in `run` after a lost in-process response
/// for `error`, as `kind` reads its finished status.
pub(crate) fn recovered<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    error: &str,
    kind: &Recovery,
    r: &mut Running,
) -> Ending {
    let status = match d.proto.status(run) {
        Ok(s) => s,
        Err(e) => return unavailable::<P>(error, &format!("status unavailable: {e:#}"), r),
    };
    let log = |l: &str| d.log(l);
    // status of a held run says done=false: the stop still wins over every file. The stop on
    // disk need not explain the step that failed, so that failure is named beside it.
    if status.get("stopped").is_some_and(Value::is_object) {
        r.lost.note(LOST, error, &log);
        return Ending::Finished(status);
    }
    if !is_done(&status) {
        return unavailable::<P>(
            error,
            &format!("the binary reports phase {}", text(&status, "phase")),
            r,
        );
    }
    // A finished run that still leaves work did not take the step that would have handed it out:
    // the answer says why, beside what is left — no write was lost.
    if (kind.leaves_work)(&status) {
        r.failed_step = Some(error.to_owned());
    }
    // A refile that lands answers for the lost step; one that does not names both failures, and
    // one that hands out work instead leaves the run unfinished.
    let again = if (kind.refiles)(&status) {
        let said = Said {
            resume: true,
            ..Said::default()
        };
        match d.proto.submit(run, &said) {
            Ok(s) if P::Life::terminal(&s) => Some(s),
            Ok(_) => {
                return Ending::Unrecorded(format!(
                    "{}; filing the finished run's record again handed out new work instead, so the run is not finished",
                    reason(error, r)
                ));
            }
            Err(e) => {
                r.lost.note(LOST, error, &log);
                r.lost
                    .note("the record's refiling", &format!("{e:#}"), &log);
                None
            }
        }
    } else {
        None
    };
    let last = again.unwrap_or(status);
    r.lost.heard(&last, &log);
    Ending::Finished(last)
}

/// Why the loop ended short of a finished run's step, and — for a submit refused on a run a
/// recovery marked stopped — what filing that stop again did.
pub(crate) struct Short {
    pub(crate) why: String,
    pub(crate) record: Option<String>,
}

impl From<String> for Short {
    fn from(why: String) -> Self {
        Self { why, record: None }
    }
}

/// A finished run's step, or why the loop ended short of it — a stop, a lost step, a refused
/// submit, a signal.
pub(crate) fn finished_step<P: Protocol>(ending: Ending) -> Result<Value, Short> {
    match ending {
        Ending::Finished(step) => Ok(step),
        Ending::Stopped(why, _) | Ending::Unrecorded(why) => Err(why.into()),
        Ending::Refused(why, record) => Err(Short {
            why,
            record: Some(record),
        }),
        Ending::Signalled(code, caught) => {
            let where_at = if matches!(caught, Caught::Starting(_)) {
                " while it started"
            } else {
                ""
            };
            Err(format!(
                "{} run was stopped by a signal (exit {code}){where_at}",
                P::Life::NAME
            )
            .into())
        }
    }
}

/// The answer to a run that ended `short` of its finished step: why, how to resume it, that
/// `none` was established — or, for a refused submit, what came of the stop's INCOMPLETE record —,
/// what the dead agents said and what was lost.
pub(crate) fn incomplete<P: Protocol>(
    d: &Driver<'_, P>,
    short: &Short,
    r: &Running,
    none: &str,
) -> Answer {
    let why = &short.why;
    let none = short.record.as_deref().unwrap_or(none);
    let run = r.run.as_ref().map(|p| p.display().to_string());
    let hint = r.run.as_deref().map(|run| d.hint(run)).unwrap_or_default();
    let mut name = P::Life::NAME.chars();
    let title: String = name
        .next()
        .map(|c| c.to_uppercase().chain(name).collect())
        .unwrap_or_default();
    // Why is what the binary or a host said: the answer is plain line by line.
    Answer {
        text: craft_review::plain::block(&format!(
            "{title} incomplete: {why}.\n\n{hint}\n\n{none}\n{}{}",
            said_section(&r.said, &r.blocked),
            r.lost.section()
        )),
        finished: false,
        step: None,
        run,
    }
}

/// Whether a finished run's record did not land.
pub(crate) fn unfiled(status: &Value) -> bool {
    status
        .get("filing")
        .is_some_and(|f| text(f, "record") != "filed")
}

/// `error`, after the account's usage limit when a round met it.
fn reason(error: &str, r: &Running) -> String {
    r.limit.as_ref().map_or_else(
        || error.to_owned(),
        |l| format!("usage limit reached: {l}; {error}"),
    )
}

fn unavailable<P: Protocol>(error: &str, state: &str, r: &Running) -> Ending {
    Ending::Unrecorded(unavailable_why::<P>(error, state, r))
}

/// Why a run whose `state` left its completion unknown ended after the lost step's `error`: no
/// fallback record filed (realm @nick/craft, node #731).
pub(crate) fn unavailable_why<P: Protocol>(error: &str, state: &str, r: &Running) -> String {
    format!(
        "{}; {state}. The {}'s completion could not be established; no fallback record was filed",
        reason(error, r),
        P::Life::NAME
    )
}
