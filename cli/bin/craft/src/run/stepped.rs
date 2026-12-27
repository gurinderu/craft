//! What the kinds that end in files the session reads — the triage's plan, the audit's report —
//! share around the loop (realm @nick/craft, nodes #588, #616): a stop on disk ends the loop as
//! the binary's last word, a stop says to resume with this command, and a step whose response was
//! lost is recovered as `craft <kind> recover` recovers it, never answered by review's fallback
//! writer.
use std::path::Path;

use craft_step::claude::lock::Held;
use serde_json::Value;

use super::drive::{Driver, Running, is_done};
use super::ending::{Answer, Caught, Ending};
use super::protocol::{Lifecycle, Protocol};
use super::recovered::{Recovered, note_lost, recover};
use super::report::{said_section, text};
use crate::unfinished::stop::FiledBefore;

const LOST: &str = "the step whose response was lost";

/// What came of a resume the binary refused before its step changed the run's state.
pub(crate) const DECLINED: &str = "No record of this stop was filed and the run was not marked: the binary refused the resume before its step changed the run's state.";

/// What came of a resume the binary refused, `e`: [`DECLINED`], unless the resume filed the stop
/// its run held before its step refused it, which it says ([`FiledBefore`]).
fn declined(e: &anyhow::Error) -> String {
    super::untaken::as_cause::<FiledBefore>(e).map_or_else(
        || DECLINED.to_owned(),
        |filed| format!("{} The run was not marked: the binary refused the resume before its step changed the run's state.", filed.line),
    )
}

/// What came of a resume naming no run: nothing to file a record of.
pub(crate) const NO_RUN: &str = "No record was filed: there is no run to file one of.";

/// What came of a run another process held: no record, no mark.
pub(crate) const BUSY: &str =
    "No INCOMPLETE record was filed and the run was not marked: another process holds it.";

/// A finished step, or the stop the binary keeps — which a held run's `status` says beside
/// `done: false`.
pub(crate) fn terminal(step: &Value) -> bool {
    is_done(step) || step.get("stopped").is_some_and(Value::is_object)
}

/// How a stop says to resume the run: this command on it.
pub(crate) fn hint(again: &str) -> String {
    format!("To resume it: {again}.")
}

/// What a kind says of the finished step a recovery ended its run with: whether its `--resume`
/// files again a record that did not land, and nothing more — still unfiled after the recovery,
/// its refile did not land —; and whether the run still leaves work a resume would hand out — the
/// lost step's error then explains why it was not done.
pub(crate) struct Recovery {
    pub(crate) refiles: fn(&Value) -> bool,
    pub(crate) leaves_work: fn(&Value) -> bool,
}

/// The run in `run` after a step whose response was lost for `error`, recovered as `craft <kind>
/// recover` recovers it ([`super::recovered`]; realm @nick/craft, node #731), its finished step
/// read as `kind` reads it.
pub(crate) fn recovered<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    (error, held): (&str, Option<Held>),
    kind: &Recovery,
    r: &mut Running,
) -> Ending {
    let log = |l: &str| d.log(l);
    match recover(d, run, held, r) {
        Recovered::Unknown(failure) => unavailable::<P>(error, &failure, r),
        Recovered::Busy(why) => super::drive::busy_said::<P>(run, "recover its lost step", &why),
        // A refile that hands out work instead leaves the run unfinished.
        Recovered::Unrecorded { why, .. } => {
            Ending::Unrecorded(format!("{}; {why}", reason(error, r)))
        }
        Recovered::Stopped {
            phase,
            filed,
            gate_cut,
            ..
        } => {
            note_lost(d, &filed, r);
            let at = if phase.is_empty() {
                String::new()
            } else {
                format!("; the binary reports phase {phase}")
            };
            Ending::Recovered(format!("{}{at}", reason(error, r)), filed.line, gate_cut)
        }
        // status of a held run says done=false: the stop still wins over every file. The stop on
        // disk need not explain the step that failed, so that failure is named beside it.
        Recovered::Finished(step) if step.get("stopped").is_some_and(Value::is_object) => {
            r.lost.note(LOST, error, &log);
            Ending::Finished(step)
        }
        Recovered::Finished(step) => {
            // A finished run that still leaves work did not take the step that would have handed
            // it out: the answer says why, beside what is left — no write was lost.
            if (kind.leaves_work)(&step) {
                r.failed_step = Some(error.to_owned());
            }
            // A refile that landed answers for the lost step; one that did not names both
            // failures, its own said in the step's telemetry.
            if (kind.refiles)(&step) {
                r.lost.note(LOST, error, &log);
            }
            r.lost.heard(&step, &log);
            Ending::Finished(step)
        }
    }
}

/// Why the loop ended short of a finished run's step, and — for a submit refused on a run a
/// recovery marked stopped — what filing that stop again did.
#[derive(Default)]
pub(crate) struct Short {
    pub(crate) why: String,
    pub(crate) record: Option<String>,
    /// What filing the stop the loop ended the run on did ([`super::stop_filed`]), said as the
    /// answer's word on the record.
    pub(crate) stop: Option<String>,
}

impl From<String> for Short {
    fn from(why: String) -> Self {
        Self {
            why,
            ..Self::default()
        }
    }
}

/// How a stopping signal ended a run of the kind `P`, `where_at` where it caught it.
pub(super) fn signalled<P: Protocol>(code: u8, where_at: &str) -> String {
    format!(
        "{} run was stopped by a signal (exit {code}){where_at}",
        P::Life::NAME
    )
}

/// A finished run's step, or why the loop ended short of it — a stop, a lost step, a refused
/// submit, a signal.
pub(crate) fn finished_step<P: Protocol>(ending: Ending) -> Result<Value, Short> {
    match ending {
        Ending::Finished(step) => Ok(step),
        Ending::Stopped(why, _) | Ending::Unrecorded(why) => Err(why.into()),
        Ending::Busy(why) => Err(Short {
            why,
            record: Some(BUSY.to_owned()),
            stop: None,
        }),
        Ending::NoRun(why) => Err(Short {
            why,
            record: Some(NO_RUN.to_owned()),
            stop: None,
        }),
        Ending::Declined(why, e) => Err(Short {
            why,
            record: Some(declined(&e)),
            stop: None,
        }),
        Ending::Refused(why, record) | Ending::Recovered(why, record, _) => Err(Short {
            why,
            record: Some(record),
            stop: None,
        }),
        Ending::Signalled(code, caught) => {
            let where_at = if matches!(caught, Caught::Starting(_)) {
                " while it started"
            } else {
                ""
            };
            Err(signalled::<P>(code, where_at).into())
        }
    }
}

/// The answer to a run that ended `short` of its finished step: why, how to resume it, that
/// `none` was established — or, for a refused submit, a recovered stop or a stop the loop filed,
/// what came of the stop's INCOMPLETE record —, what the dead agents said and what was lost.
pub(crate) fn incomplete<P: Protocol>(
    d: &Driver<'_, P>,
    short: &Short,
    r: &Running,
    none: &str,
) -> Answer {
    // A run never named has no resume to say; a reason the loop ended with its hint already
    // (`drive.rs`) says it once, on its own line (realm @nick/craft, node #758).
    let hint = r.run.as_deref().map(|run| d.hint(run));
    let why = hint
        .as_deref()
        .and_then(|h| short.why.strip_suffix(h))
        .map_or(short.why.as_str(), str::trim_end);
    // What the binary or a host said, its later lines indented under the answer's own.
    let why = &craft_review::plain::indented(why);
    // The stop the loop filed names the record; nothing else is said of it.
    let record = short
        .record
        .as_deref()
        .or(short.stop.as_deref())
        .unwrap_or(none);
    let run = r.run.as_ref().map(|p| p.display().to_string());
    let says_next = hint.is_some();
    let hint = hint.map_or_default(|h| format!("{h}\n\n"));
    let mut name = P::Life::NAME.chars();
    let title: String = name
        .next()
        .map_or_default(|c| c.to_uppercase().chain(name).collect());
    // Why is what the binary or a host said: the answer is plain line by line.
    Answer {
        text: craft_review::plain::block(&format!(
            "{title} incomplete: {}\n\n{hint}{record}\n{}{}",
            sentence(why),
            said_section(&r.said, &r.blocked),
            r.lost.section()
        )),
        finished: false,
        says_next,
        step: None,
        run,
    }
}

/// `why` ended by one period: its own, when it already has one.
pub(crate) fn sentence(why: &str) -> String {
    if why.ends_with('.') {
        why.to_owned()
    } else {
        format!("{why}.")
    }
}

/// Whether a finished run's record did not land.
pub(crate) fn unfiled(status: &Value) -> bool {
    status
        .get("filing")
        .is_some_and(|f| text(f, "record") != "filed")
}

/// `error`, after the account's usage limit or the pace's give-up on the request rate when a round
/// met it.
fn reason(error: &str, r: &Running) -> String {
    r.limit.as_ref().map_or_else(
        || error.to_owned(),
        |l| {
            if craft_step::stop::rate_given_up(l) {
                format!("{l}; {error}")
            } else {
                format!("usage limit reached: {l}; {error}")
            }
        },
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

#[cfg(test)]
mod tests {
    /// A resume declined after it filed the stop its run held says it filed it, never that no
    /// record was filed; one that filed nothing new says [`super::DECLINED`] (realm @nick/craft,
    /// node #946).
    #[test]
    fn a_declined_resume_says_what_its_filing_of_the_held_stop_did() {
        let refused = || anyhow::anyhow!("refused");
        let plain = crate::run::untaken::Untaken(refused()).into();
        assert_eq!(super::declined(&plain), super::DECLINED);
        let filed = crate::unfinished::stop::FiledBefore {
            line: craft_step::unfinished::IN_STORE.to_owned(),
            lost: Vec::new(),
        };
        let after = crate::run::untaken::Untaken(refused().context(filed)).into();
        let said = super::declined(&after);
        assert!(said.starts_with(craft_step::unfinished::IN_STORE), "{said}");
        assert!(!said.contains("No record of this stop was filed"), "{said}");
    }
}
