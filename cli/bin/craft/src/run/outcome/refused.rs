//! What came of a run whose tool uses the host refused (realm @nick/craft, node #857): with no
//! answer, it could not look — nothing it tried went through, or a refusal was aimed at the task's
//! own files — or the refusal was incidental and it is handed out again; with an answer, the
//! answer stands and is said degraded.

use std::path::Path;

use craft_agent::AgentReply;
use craft_agent::opencode::stream::{Denial, said_once};
use craft_review::blocked;

use super::super::host::Host;
use super::super::task::Task;
use super::{Outcome, last_line, one_line, tail, write_answer};

/// The outcome of `task`'s run that gave no answer after the host refused it `denials`; `looked`,
/// another of its tool uses went through; `said`, its stderr and reply text.
pub(super) fn no_answer(
    task: &Task,
    (denials, looked): (&[Denial], bool),
    (stderr, stdout): (&str, &str),
    host: &Host,
) -> Outcome {
    let said = said_once(denials);
    if could_not_look(task, denials, looked) {
        return denied(task, &said, host);
    }
    Outcome::Unanswered {
        why: format!(
            "{} gave no answer: {}; it also refused {}, none of them the task's own files",
            host.name(),
            tail(stderr, stdout),
            said.join("; ")
        ),
        said: last_line(stderr),
        // Its stdout is the agent's reply text, not why it gave none.
        wrote: last_line(stderr),
    }
}

/// Whether a run with no answer whose tool uses `denials` the host refused could not look: none of
/// its tool uses went through (`looked` false), or one refused was aimed at the task's own files —
/// its prompt, its schema or the run's folder they lie in. Otherwise a refusal was incidental to
/// why it gave none, and asked again it may answer.
fn could_not_look(task: &Task, denials: &[Denial], looked: bool) -> bool {
    !looked || denials.iter().any(|d| aimed_at_own(task, &d.target))
}

/// Whether `target` — a path, a command or a pattern — names `task`'s prompt or schema, or the
/// run's folder (`<run>/tasks/<id>.md`'s), which is never the file system's root.
fn aimed_at_own(task: &Task, target: &str) -> bool {
    let files = [&task.prompt_file, &task.schema_file].map(|p| p.display().to_string());
    let run = task
        .prompt_file
        .parent()
        .and_then(Path::parent)
        .filter(|r| r.parent().is_some())
        .map(|r| r.display().to_string());
    files.iter().any(|f| target.contains(f.as_str()))
        || run.is_some_and(|r| {
            target == r || target.contains(&format!("{r}{}", std::path::MAIN_SEPARATOR))
        })
}

/// The degraded note of `task`, answered though the host refused it the tool uses `denials`, each
/// named once.
pub(super) fn refused_note(task: &Task, denials: &[String], host: &Host) -> String {
    let mut once: Vec<&str> = Vec::new();
    for d in denials {
        if !once.contains(&d.as_str()) {
            once.push(d);
        }
    }
    format!(
        "task {}: {} refused it {} and it answered anyway — its answer may rest on less than its task asked it to read.",
        task.label,
        host.name(),
        once.join(", ")
    )
}

/// A run with no answer that could not look ([`could_not_look`]; `denials`, in words): asked again
/// it meets the same refusal. Where the task's schema lets an answer say so, that is its answer, in
/// the host's words, for the binary to fail the task with; elsewhere it is left unanswered with
/// those words.
fn denied(task: &Task, denials: &[String], host: &Host) -> Outcome {
    let what = format!("{} denied {}", host.name(), denials.join("; "));
    let answer = serde_json::json!({ blocked::FIELD: {"couldNotLook": true, "what": what} });
    let says = std::fs::read_to_string(&task.schema_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .is_some_and(|schema| blocked::said(&schema, &answer).is_some());
    if says {
        let reply = AgentReply {
            structured: Some(answer),
            text: None,
            usage: craft_agent::Usage::default(),
            cost_usd: 0.0,
            denials: denials.to_vec(),
            identity: None,
        };
        return write_answer(task, &reply);
    }
    Outcome::Unanswered {
        why: format!("{what} and gave no answer"),
        said: one_line(&what),
        wrote: one_line(&what),
    }
}
