//! How a driven run ends, and its answer (realm @nick/craft, nodes #40, #453): a finished run with
//! its telemetry notes, and — when its work was cut short or a round died whole — what the dead
//! agents said; a run the binary never finished, filed INCOMPLETE; a submit that failed, recovered
//! as `craft review recover` recovers it.

use std::path::Path;

use serde_json::Value;

use super::drive::{Driver, Running, is_done, steps};
use super::protocol::{Lifecycle, Protocol};
use super::recovered::{Recovered, note_lost, recover};
use super::stepped;
use craft_review::filing::{StopCause, UNFINISHED};
use craft_step::claude::lock::Held;

use super::report::{cut_short, finished_answer, resume_hint, said_section, stopped_answer, text};

/// How the loop ended.
#[derive(Debug)]
pub(crate) enum Ending {
    /// The binary's finished step.
    Finished(Value),
    /// The loop stopped before the binary finished the run: why, and its class for the record.
    Stopped(String, StopCause),
    /// A stopping signal ended the loop: the exit status it asks for, and where it caught the run.
    Signalled(u8, Caught),
    /// The binary finished the run but kept no finished step to file its record from.
    Unrecorded(String),
    /// A plain submit refused on a run a recovery run by hand marked stopped: the refusal's words,
    /// and what filing that recovery's stop again did ([`super::refiled`]).
    Refused(String, String),
    /// A step whose response was lost, its run stopped where it stood by the recovery, which filed
    /// its stop ([`super::recovered`]): why, what that filing did, and whether the recovery read
    /// the run's start as cut short during its gate (an audit's).
    Recovered(String, String, bool),
    /// A step that never ran because another process held the run's lock ([`super::lock::Busy`]):
    /// why. Nothing was filed or marked.
    Busy(String),
    /// A resume naming a directory that does not exist: why. There is no run to file or resume.
    NoRun(String),
    /// A resume the binary refused having taken nothing ([`super::untaken::Untaken`]): why, and
    /// the refusal. Nothing of the run was taken, filed or marked.
    Declined(String, anyhow::Error),
}

/// Where a stopping signal caught the run.
#[derive(Debug)]
pub(crate) enum Caught {
    /// Past its start (a round's tasks stopped, or a resume): a resume picks it up.
    Running,
    /// While the binary opened it, cutting it short; the start's own error when it failed.
    Starting(Option<anyhow::Error>),
}

/// The answer, and whether the run finished with its work whole.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) text: String,
    pub(crate) finished: bool,
    /// Whether the text of a run not finished whole says how to go on: a resume, or a start afresh.
    /// One that says neither has nothing left for a resume to hand out — the binary ended the run,
    /// or never opened it. Never of a run finished whole.
    pub(crate) says_next: bool,
    /// The finished step, when the binary finished the run.
    pub(crate) step: Option<Value>,
    /// The run directory, once the run had one.
    pub(crate) run: Option<String>,
}

/// Whether `why` ends on the hint that resumes the loop's run, as the loop words a stop it leaves
/// to a resume (`drive.rs`).
fn hinted<P: Protocol>(d: &Driver<'_, P>, why: &str, r: &Running) -> bool {
    r.run
        .as_deref()
        .is_some_and(|run| why.ends_with(&d.hint(run)))
}

/// `answer`, then each note that says something — what the agents and the filing said, plain line
/// by line ([`craft_review::plain::block`]). Each is a section the binary builds, its heading and
/// rows its own, a host's words one line each inside it, so it is not indented.
fn with_notes(answer: &str, notes: &[String]) -> String {
    let mut parts = vec![answer.to_owned()];
    parts.extend(
        notes
            .iter()
            .filter(|n| !n.is_empty())
            .map(|n| craft_review::plain::block(n)),
    );
    parts.join("\n\n")
}

/// A finished run published on its PR, or the step loop to its end: its answer, and the exit
/// every kind's run command ends with ([`super::exit_of`]) — the stopping signal's, the busy exit
/// when another process held the run so its step never ran, or the answer's own.
pub(crate) async fn drive<P: Protocol>(
    d: &Driver<'_, P>,
    resume: Option<&Path>,
    comment: bool,
) -> (Answer, u8) {
    let (answer, busy) = driven(d, resume, comment).await;
    let code = super::exit_of(*d.round.stop.borrow(), &answer, busy);
    (answer, code)
}

/// [`drive`]'s answer, and whether another process held the run so its step never ran.
async fn driven<P: Protocol>(
    d: &Driver<'_, P>,
    resume: Option<&Path>,
    comment: bool,
) -> (Answer, bool) {
    if let (Some(run), true) = (resume, comment) {
        if let Some(code) = *d.round.stop.borrow() {
            return (
                Answer {
                    text: stopped_answer(&format!(
                        "the publication of {} was stopped by a signal (exit {code}); nothing was posted",
                        run.display()
                    )),
                    finished: false,
                    says_next: false,
                    step: None,
                    run: Some(run.display().to_string()),
                },
                false,
            );
        }
        return publish_after(d, run);
    }
    let mut r = Running::default();
    let ending = steps(d, resume, &mut r).await;
    let busy = matches!(ending, Ending::Busy(_));
    (P::Life::ended(d, ending, &mut r), busy)
}

fn publish_after<P: Protocol>(d: &Driver<'_, P>, run: &Path) -> (Answer, bool) {
    let stopped = |why: String| Answer {
        text: stopped_answer(&why),
        finished: false,
        says_next: false,
        step: None,
        run: Some(run.display().to_string()),
    };
    match d.proto.comment(run) {
        Err(e) if e.is::<super::lock::Busy>() => (
            stopped(format!(
                "the publication of {} could not take its step: another process holds the run ({e:#}); nothing was posted — try again once that process lets the run go",
                run.display()
            )),
            true,
        ),
        Err(e) => (
            stopped(format!(
                "the publication of {} did not finish: {e:#}",
                run.display()
            )),
            false,
        ),
        Ok(step) if !is_done(&step) => (
            stopped("the binary answered with no finished run".into()),
            false,
        ),
        Ok(step) => {
            let mut r = Running::default();
            r.lost.heard(&step, &|l| d.log(l));
            let again = (d.again)(text(&step, "run"));
            (
                Answer {
                    text: with_notes(&finished_answer(&step, &again), &[r.lost.section()]),
                    finished: true,
                    says_next: false,
                    run: Some(run.display().to_string()),
                    step: Some(step),
                },
                false,
            )
        }
    }
}

/// The review's answer to how the loop ended ([`super::protocol::Review`]).
pub(crate) fn reviewed<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
    let log = |l: &str| d.log(l);
    let run = r.run.as_ref().map(|p| p.display().to_string());
    match ending {
        Ending::Finished(step) => {
            if let Some(line) = step
                .get("unlinked")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                r.note_filed(line.to_owned(), &log);
            }
            let cut = cut_short(text(&step, "verdict"));
            let said = if cut || r.all_died {
                said_section(&r.said, &r.blocked)
            } else {
                String::new()
            };
            let again = (d.again)(text(&step, "run"));
            let notes = r.lost.settled(&step, &again, &log);
            // The answer names the resume of a stopped run, the notes the one that files a record
            // that did not land; any other end names none.
            let stopped = step.get("stopped").is_some_and(Value::is_object);
            let filed = step
                .get("filing")
                .is_some_and(|f| text(f, "record") == "filed");
            Answer {
                text: with_notes(&finished_answer(&step, &again), &[said, unlinked(r), notes]),
                finished: !cut,
                says_next: cut && (stopped || !filed),
                step: Some(step),
                run,
            }
        }
        Ending::Unrecorded(why) => {
            r.lost.note("the run record", &why, &log);
            let says_next = hinted(d, &why, r);
            let answer = stopped_answer(&format!("review lost the run's last step: {why}"));
            Answer {
                text: with_notes(
                    &answer,
                    &[said_section(&r.said, &r.blocked), r.lost.section()],
                ),
                finished: false,
                says_next,
                step: None,
                run,
            }
        }
        Ending::Signalled(code, caught) => signalled(d, code, &caught, r),
        Ending::Refused(why, record) => held(d, &why, record, r, run),
        Ending::Busy(why) => held(d, &why, String::new(), r, run),
        Ending::Stopped(why, cause) => {
            let mut not_run = vec![UNFINISHED, cause.note()];
            not_run.extend(r.stop_line.as_deref());
            let filed = r
                .run
                .as_deref()
                .and_then(|run| d.proto.unfinished(run, &not_run));
            note_filed(filed, r, &log);
            stopped(d, &why, r, run)
        }
        // A stop the recovery filed (what did not land noted), or none to file — no run, a resume
        // refused outright —: said as any stop is.
        Ending::Recovered(why, ..) | Ending::NoRun(why) | Ending::Declined(why, _) => {
            stopped(d, &why, r, run)
        }
    }
}

/// The answer to a run whose step another process kept it from — a submit refused on a run a
/// recovery marked, `record` saying what filing that stop again did, or a run another held —:
/// `why`, and how to resume it.
fn held<P: Protocol>(
    d: &Driver<'_, P>,
    why: &str,
    record: String,
    r: &Running,
    run: Option<String>,
) -> Answer {
    let hint = r.run.as_deref().map_or_default(|run| d.hint(run));
    Answer {
        text: with_notes(
            &stopped_answer(why),
            &[
                hint,
                record,
                said_section(&r.said, &r.blocked),
                unlinked(r),
                r.lost.section(),
            ],
        ),
        finished: false,
        says_next: r.run.is_some(),
        step: None,
        run,
    }
}

/// The answer to a run the loop stopped for `why`, its stop filed.
/// What filing a stopped run did, noted in `r`: the lines of what did not land as its telemetry;
/// a round link that could not be left apart, as no record of the store, so its failure is never
/// read as a lost record (realm @nick/craft, node #982).
fn note_filed(filed: Option<Vec<String>>, r: &mut Running, log: &dyn Fn(&str)) {
    for line in filed.into_iter().flatten() {
        r.note_filed(line, log);
    }
}

/// The answer's word on a round link the stop could not leave; `""` when it left one or none.
fn unlinked(r: &Running) -> String {
    r.unlinked.as_deref().map_or_else(String::new, |line| {
        format!("⚠️ {line}: the branch's next round builds on an older round.")
    })
}

fn stopped<P: Protocol>(d: &Driver<'_, P>, why: &str, r: &Running, run: Option<String>) -> Answer {
    Answer {
        text: with_notes(
            &stopped_answer(why),
            &[
                said_section(&r.said, &r.blocked),
                unlinked(r),
                r.lost.section(),
            ],
        ),
        finished: false,
        says_next: hinted(d, why, r),
        step: None,
        run,
    }
}

/// A start a stopping signal cut short: a resume would not prepare its gate, sources and consumers
/// list again (realm @nick/craft, node #544).
const FRESH: &str = "The start was cut short: its gate, sources and consumers list are incomplete, and a resume does not prepare them again. Start a fresh review: this command again, without `--run`.";

/// A run a stopping signal ended: filed INCOMPLETE with that reason, answered with how to resume —
/// or, for a stop during the start (with the start's own error when it failed), with a fresh
/// review.
fn signalled<P: Protocol>(d: &Driver<'_, P>, code: u8, caught: &Caught, r: &mut Running) -> Answer {
    let log = |l: &str| d.log(l);
    let stopped = format!("review run was stopped by a signal (exit {code})");
    let why = match caught {
        Caught::Running => stopped,
        Caught::Starting(None) => format!("{stopped} while it started"),
        Caught::Starting(Some(error)) => {
            format!("{stopped} while it started, and the start failed: {error:#}")
        }
    };
    let run = r.run.as_ref().map(|p| p.display().to_string());
    let filed = r
        .run
        .as_deref()
        .and_then(|run| d.proto.unfinished(run, &[&why]));
    note_filed(filed, r, &log);
    let resume = match caught {
        Caught::Starting(_) => FRESH.to_owned(),
        Caught::Running => run
            .as_deref()
            .map_or_default(|run| resume_hint(&(d.again)(run))),
    };
    let says_next = !resume.is_empty();
    Answer {
        text: with_notes(
            &stopped_answer(&why),
            &[resume, unlinked(r), r.lost.section()],
        ),
        finished: false,
        says_next,
        step: None,
        run,
    }
}

/// A step whose response was lost, recovered as its kind recovers it.
pub(crate) fn recovered<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    (error, held): (&str, Option<Held>),
    r: &mut Running,
) -> Ending {
    P::Life::recovered(d, run, (error, held), r)
}

/// A review's step whose response was lost may still have finished the run: recovered as `craft
/// review recover` recovers it ([`super::recovered`]). A finished run whose record did not land is
/// filed again (`--resume`); one not finished is stopped where it stands, filed INCOMPLETE once for
/// the cause the loop saw and marked against a plain submit; a run whose lock or status cannot be
/// had leaves its completion unknown, and no fallback record is filed (realm @nick/craft, node
/// #731).
pub(crate) fn review_recovered<P: Protocol>(
    d: &Driver<'_, P>,
    run: &Path,
    (error, held): (&str, Option<Held>),
    r: &mut Running,
) -> Ending {
    match recover(d, run, held, r) {
        Recovered::Busy(why) => super::drive::busy_said::<P>(run, "recover its lost step", &why),
        Recovered::Unknown(failure) => {
            // The review's answer names no resume of its own: the run and how to resume it are
            // said here, as a stop says them.
            let why = stepped::unavailable_why::<P>(error, &failure, r);
            Ending::Unrecorded(format!(
                "{why}. The run is in {}. {}",
                run.display(),
                d.hint(run)
            ))
        }
        Recovered::Finished(last) => {
            d.log(&format!(
                "the run's last step could not be read; the binary says it ended: {}",
                text(&last, "verdict")
            ));
            r.lost.heard(&last, &|l| d.log(l));
            Ending::Finished(last)
        }
        Recovered::Unrecorded {
            verdict, report, ..
        } => Ending::Unrecorded(format!(
            "the craft binary finished the run ({verdict}; its report is {report}) but kept no finished step to file its record from, so the run store has no record of it"
        )),
        Recovered::Stopped {
            standing, filed, ..
        } => {
            note_lost(d, &filed, r);
            let at = if standing.is_empty() {
                String::new()
            } else {
                format!(" (the binary reports {standing})")
            };
            Ending::Recovered(
                format!(
                    "review stopped{at}: {error}. The run is in {}. {}",
                    run.display(),
                    d.hint(run)
                ),
                filed.line,
                false,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    /// A note beside the answer — what the agents and the filing said — is plain line by line,
    /// and an empty one is left out (realm @nick/craft, node #858).
    #[test]
    fn a_note_beside_the_answer_is_plain() {
        let note = "\u{1b}]0;x\u{7}the run record \u{1b}[31mlost\u{1b}[0m\nread-only".to_owned();
        assert_eq!(
            super::with_notes("answer", &[String::new(), note]),
            "answer\n\nthe run record lost\nread-only"
        );
    }
}
