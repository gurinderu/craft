//! What came of a run whose tool uses the host refused (realm @nick/craft, node #857): with no
//! answer, it could not look — nothing it tried went through, or a refusal was aimed at the task's
//! own files, its prompt or its schema — or the refusal was incidental and it is handed out again;
//! with an answer, the answer stands and is said degraded.

mod own;

use std::path::{Path, PathBuf};

use craft_agent::AgentReply;
use craft_agent::opencode::stream::{Denial, each_once, said_once};
use craft_review::blocked;

use super::super::host::Host;
use super::super::task::Task;
use super::{Outcome, last_line, one_line, tail, write_answer};

/// How many characters of one refused tool use a note keeps.
const KEPT: usize = 200;
/// How many refused tool uses a note lists.
const LISTED: usize = 10;

/// A run that gave no answer after the host refused it `denials`: `looked`, another of its tool
/// uses went through; `cwd`, where they ran; `stderr` and `stdout`, what it said.
pub(super) struct Refusal<'a> {
    pub(super) denials: &'a [Denial],
    pub(super) looked: bool,
    pub(super) cwd: &'a Path,
    pub(super) stderr: &'a str,
    pub(super) stdout: &'a str,
}

/// The outcome of `task`'s run that gave no answer after the host refused it.
pub(super) fn no_answer(task: &Task, r: &Refusal<'_>, host: &Host) -> Outcome {
    let said = listed(&said_once(r.denials));
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if could_not_look(task, r, home.as_deref()) {
        return denied(task, &said, host);
    }
    let refused = said.join("; ");
    // opencode writes nothing on stderr: the refusal is then the words it gave no answer with.
    let words =
        || last_line(r.stderr).or_else(|| one_line(&format!("{} refused {refused}", host.name())));
    Outcome::Unanswered {
        why: format!(
            "{} gave no answer: {}; it also refused {refused}, none of them the task's own files",
            host.name(),
            tail(r.stderr, r.stdout),
        ),
        said: words(),
        // Its stdout is the agent's reply text, not why it gave none.
        wrote: words(),
    }
}

/// Whether a run with no answer could not look: none of its tool uses went through, or one refused
/// was aimed at the task's own files ([`own::Own`]). Otherwise a refusal was incidental to why it
/// gave none — another file of the run's folder too, such as the consumers list a lens is pointed
/// at as extra context, or the folder itself — and asked again it may answer.
fn could_not_look(task: &Task, r: &Refusal<'_>, home: Option<&Path>) -> bool {
    if !r.looked {
        return true;
    }
    let own = own::Own::of(task);
    r.denials
        .iter()
        .any(|d| own.named_in(&d.target, r.cwd, home))
}

/// `text` as one line, cut to [`KEPT`] characters with an ellipsis.
fn kept(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= KEPT {
        return one;
    }
    let mut cut: String = one.chars().take(KEPT).collect();
    cut.push('…');
    cut
}

/// `refusals` each [`kept`], the first [`LISTED`] of them and how many more.
fn listed(refusals: &[String]) -> Vec<String> {
    let mut out: Vec<String> = refusals.iter().take(LISTED).map(|r| kept(r)).collect();
    let more = refusals.len().saturating_sub(LISTED);
    if more > 0 {
        out.push(format!("and {more} more"));
    }
    out
}

/// The degraded note of `task`, answered though the host refused it the tool uses `denials`, each
/// named once and [`kept`], [`LISTED`] of them.
pub(super) fn refused_note(task: &Task, denials: &[String], host: &Host) -> String {
    let once = each_once(denials.iter().map(|d| kept(d)));
    format!(
        "task {}: {} refused it {} and it answered anyway — its answer may rest on less than its task asked it to read.",
        task.label,
        host.name(),
        listed(&once).join(", ")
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

#[cfg(test)]
#[path = "refused_tests.rs"]
mod tests;
