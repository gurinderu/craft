//! The audit ends with its verdict and the report the session reads, never a review verdict or a
//! substitute record; an audit stopped, left INCOMPLETE, or whose report cannot be read is never
//! answered as a clean one (realm @nick/craft, node #588).
use serde_json::Value;

use crate::run::drive::{Driver, Running, is_done};
use crate::run::ending::{Answer, Caught, Ending};
use crate::run::protocol::Protocol;
use crate::run::report::{said_section, text};
use crate::run::stepped;

use super::outcome::{Outcome, outcome};

/// A start a stopping signal cut short and that failed — its gate stopped, so no lens opened —
/// is gone on with by no resume: a new audit runs the gate again (realm @nick/craft, node #759).
const START_AGAIN: &str = "No finished pass was established. Start a new audit: this command again, without `--run`; a resume does not run the gate again.";

pub(crate) fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
    if let Ending::Signalled(code, Caught::Starting(Some(error))) = &ending {
        return Answer {
            text: format!(
                "Audit stopped: a signal (exit {code}) came while it started, and the start ended: {error}.\n\n{START_AGAIN}\n\n{}",
                r.lost.section()
            ),
            finished: false,
            step: None,
            run: r.run.as_ref().map(|p| p.display().to_string()),
        };
    }
    match stepped::finished_step::<P>(ending) {
        Ok(step) => {
            let run = r.run.as_ref().map(|p| p.display().to_string());
            finished(d, step, r, run)
        }
        Err(why) => stepped::incomplete(d, &why, r, "No finished pass was established."),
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
                let said = said_section(&r.said);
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
    Answer {
        text: format!("{body}\n\n{}{refile}", r.lost.section()),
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
