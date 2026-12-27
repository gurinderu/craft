//! Triage ends with a plan, never a review verdict or a substitute review record (#616).
use serde_json::Value;

use crate::run::drive::{Driver, Running, is_done};
use crate::run::ending::{Answer, Ending};
use crate::run::protocol::Protocol;
use crate::run::report::text;
use crate::run::{stepped, stop_filed};

pub(crate) fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
    match stop_filed::ended_step(d, ending, r) {
        Ok(step) => {
            let run = r.run.as_ref().map(|p| p.display().to_string());
            finished(d, step, r, run)
        }
        Err(short) => {
            stepped::incomplete(d, &short, r, "No terminal triage record was established.")
        }
    }
}

fn finished<P: Protocol>(
    d: &Driver<'_, P>,
    mut step: Value,
    r: &mut Running,
    run: Option<String>,
) -> Answer {
    let checked = craft_triage::step::outcome(&step);
    let mut says_next = false;
    let (complete, body) = match checked {
        Ok(craft_triage::step::Outcome::Stopped(reason)) => {
            // A stale file named alongside a stop cannot become a plan result event.
            clear_plan(&mut step);
            let record = stop_filed::stop_record(d, &step, r);
            says_next = r.run.is_some();
            (
                false,
                format!(
                    "Triage stopped: {}\n\n{}{}",
                    stepped::sentence(&craft_review::plain::indented(&reason)),
                    r.run.as_deref().map_or_default(|p| d.hint(p)),
                    stop_filed::said_after(&record)
                ),
            )
        }
        Ok(craft_triage::step::Outcome::Plan {
            complete,
            summary,
            notes,
        }) => {
            if let Some(o) = step.as_object_mut() {
                o.insert("summary".into(), Value::String(summary.clone()));
            }
            (
                complete,
                format!(
                    "The plan is {}.\n\n{summary}\n\n{}",
                    text(&step, "planFile"),
                    notes
                        .iter()
                        .map(|n| craft_review::plain::indented(n))
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            )
        }
        Err(e) => {
            clear_plan(&mut step);
            (false, format!("Triage incomplete: {e}"))
        }
    };
    let hint = if is_done(&step)
        && step.get("stopped").is_none()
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
    // The plan's summary and notes are what agents wrote: the answer is plain line by line.
    Answer {
        text: craft_review::plain::block(&format!("{body}\n\n{}{hint}", r.lost.section())),
        finished: complete,
        says_next: !complete && (says_next || !hint.is_empty()),
        step: Some(step),
        run,
    }
}

fn clear_plan(step: &mut Value) {
    if let Some(o) = step.as_object_mut() {
        o.remove("planFile");
        o.remove("summary");
    }
}
