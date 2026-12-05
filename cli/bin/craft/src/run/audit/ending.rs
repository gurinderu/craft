//! The audit ends with its verdict and the report the session reads, never a review verdict or a
//! substitute record; an audit stopped, left INCOMPLETE, or whose report cannot be read is never
//! answered as a clean one (realm @nick/craft, node #588).
use std::path::Path;

use serde_json::Value;

use crate::run::drive::{Driver, Running, is_done};
use crate::run::ending::{Answer, Caught, Ending};
use crate::run::protocol::Protocol;
use crate::run::report::{said_section, text};
use crate::run::stepped;

use super::outcome::{Outcome, outcome};

/// A start a stopping signal cut short and that failed: its error says how to start again — a cut
/// gate opened no lens, and no resume runs the gate again (realm @nick/craft, node #759).
const START_AGAIN: &str =
    "No finished pass was established, and a resume does not run the mechanical gate again.";

/// Whether the run in `run` was cut short while its gate ran: no resume goes on with it.
fn gate_cut(run: &Path) -> bool {
    craft_audit::state::load(run).is_ok_and(|s| s.gate_cut)
}

/// The answer to a resume of a run its start cut short during the gate: a new audit, never a
/// resume hint.
fn cut_answer(run: &Path, r: &Running) -> Answer {
    Answer {
        text: format!(
            "Audit stopped: the run in {} was cut short while its mechanical gate ran, so no lens ran, and a resume does not run the gate again.\n\nStart a new audit: this command without `--run`; a `--run-dir` you give must be another directory than {0}.\n\n{}",
            run.display(),
            craft_review::plain::block(&r.lost.section())
        ),
        finished: false,
        step: None,
        run: Some(run.display().to_string()),
    }
}

pub(crate) fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
    if let Ending::Signalled(code, Caught::Starting(Some(error))) = &ending {
        return Answer {
            text: craft_review::plain::block(&format!(
                "Audit stopped: a signal (exit {code}) came while it started, and the start ended: {error}.\n\n{START_AGAIN}\n\n{}",
                r.lost.section()
            )),
            finished: false,
            step: None,
            run: r.run.as_ref().map(|p| p.display().to_string()),
        };
    }
    if let Some(run) = r.run.clone().filter(|run| gate_cut(run)) {
        return cut_answer(&run, r);
    }
    match stepped::finished_step::<P>(ending) {
        Ok(step) => {
            let run = r.run.as_ref().map(|p| p.display().to_string());
            finished(d, step, r, run)
        }
        Err(short) => stepped::incomplete(d, &short, r, "No finished pass was established."),
    }
}

fn finished<P: Protocol>(
    d: &Driver<'_, P>,
    mut step: Value,
    r: &mut Running,
    run: Option<String>,
) -> Answer {
    let hint = || r.run.as_deref().map(|p| d.hint(p)).unwrap_or_default();
    let (complete, body) = match outcome(&step) {
        Ok(Outcome::Stopped(why)) => {
            clear(&mut step);
            (false, format!("Audit stopped: {why}.\n\n{}", hint()))
        }
        Ok(Outcome::Pass { complete, lines }) => {
            let mut body = lines.join("\n\n");
            if !complete {
                body.push_str(&format!(
                    "\n\nTo read what it left: {}.",
                    (d.again)(text(&step, "run"))
                ));
                let said = said_section(&r.said, &r.blocked);
                if !said.is_empty() {
                    body.push_str(&format!("\n\n{said}"));
                }
            }
            (complete, body)
        }
        Err(e) => {
            clear(&mut step);
            (false, format!("Audit incomplete: {e}.\n\n{}", hint()))
        }
    };
    // Whatever the step says, a failed step that left the work undone is said beside it.
    let body = match &r.failed_step {
        Some(error) => {
            format!("{body}\n\nIts last step, which would have gone on with it, failed: {error}.")
        }
        None => body,
    };
    let refile = if is_done(&step)
        && complete
        && step
            .get("filing")
            .is_some_and(|f| text(f, "record") != "filed")
    {
        format!(
            "\nThe run record can be filed again: {}.",
            (d.again)(text(&step, "run"))
        )
    } else {
        String::new()
    };
    // Its lines carry what the gate's tools and the agents said: plain line by line.
    Answer {
        text: craft_review::plain::block(&format!("{body}\n\n{}{refile}", r.lost.section())),
        finished: complete,
        step: Some(step),
        run,
    }
}

/// A step's verdict and report, which a stop or an unreadable end must not advertise.
fn clear(step: &mut Value) {
    if let Some(o) = step.as_object_mut() {
        o.remove("verdict");
        o.remove("report");
    }
}

#[cfg(test)]
mod tests {
    use crate::run::drive::Running;

    /// A run cut short during its gate is answered with what its telemetry lost, plain (realm
    /// @nick/craft, node #858).
    #[test]
    fn a_cut_run_says_what_was_lost_plain() {
        let mut r = Running::default();
        r.lost.note_line(
            "\u{1b}]0;x\u{7}the run record \u{1b}[31mread-only\u{1b}[0m".into(),
            &|_| {},
        );
        let a = super::cut_answer(std::path::Path::new("/runs/a"), &r);
        assert!(a.text.contains("the run record read-only"), "{}", a.text);
        assert!(
            !a.text.contains('\u{1b}') && !a.text.contains('\u{7}'),
            "{:?}",
            a.text
        );
    }
}
