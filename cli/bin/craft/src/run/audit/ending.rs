//! The audit ends with its verdict and the report the session reads, never a review verdict or a
//! substitute record; an audit stopped, left INCOMPLETE, or whose report cannot be read is never
//! answered as a clean one (realm @nick/craft, node #588).
use serde_json::Value;

use crate::run::drive::{Driver, Running, is_done};
use crate::run::ending::{Answer, Caught, Ending};
use crate::run::protocol::Protocol;
use crate::run::report::{said_section, text};

use super::outcome::{Outcome, outcome};

pub(crate) fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
    let run = r.run.as_ref().map(|p| p.display().to_string());
    let why = match ending {
        Ending::Stopped(why, _) | Ending::Unrecorded(why) => why,
        Ending::Signalled(code, caught) => {
            let where_at = if matches!(caught, Caught::Starting(_)) {
                " while it started"
            } else {
                ""
            };
            format!("audit run was stopped by a signal (exit {code}){where_at}")
        }
        Ending::Finished(step) => return finished(d, step, r, run),
    };
    let hint = r.run.as_deref().map(|run| d.hint(run)).unwrap_or_default();
    Answer {
        text: format!(
            "Audit incomplete: {why}.\n\n{hint}\n\nNo finished pass was established.\n{}{}",
            said_section(&r.said),
            r.lost.section()
        ),
        finished: false,
        step: None,
        run,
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
