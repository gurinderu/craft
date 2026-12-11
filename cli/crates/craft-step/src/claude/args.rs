//! The arguments a Claude Code Workflow engine was launched with, judged by the binary rather than
//! its driver (realm @nick/craft, node #562): the driver hands them on as the JSON object the
//! Workflow gave it (`--engine-args`), and each kind reads them here — every argument it takes
//! checked and defaulted the one way, or the refusals, each with the class its INCOMPLETE record
//! files in `notRun`. The words are the ones the engines' own reading said, which the skills and
//! launchers read.

pub mod audit;
mod common;
mod launch;
pub mod review;
pub mod triage;
mod value;

#[cfg(test)]
mod tests;

use craft_store::js::{Js, Obj};
use serde::Serialize;

/// One argument refused, nothing run: what was refused and why, and the class its record files in
/// `notRun` — fixed text, ranked by exact string (`craft runs retro`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refusal {
    pub why: String,
    pub class: String,
}

impl Refusal {
    fn new(why: impl Into<String>, class: &str) -> Self {
        Self {
            why: why.into(),
            class: class.into(),
        }
    }
}

/// What a run of the engine is asked to be: a new run, a resumed one (`run=`), a finished
/// review's findings published (`run=` with `comment=true`), or the review's gate alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Start,
    Resume,
    Comment,
    Gate,
}

/// An argument the binary refused past the engine's own reading of them — a value only the run can
/// judge, such as a triage with no source — in the kind's words: why, and the class its record
/// files, as every refusal is printed to the driver.
#[must_use]
pub fn refused_value(kind: &str, why: &str) -> Refusal {
    Refusal::new(
        format!("{kind}: {why}. Nothing ran."),
        &format!("an argument value {kind} cannot use was refused, nothing ran"),
    )
}

/// Every argument the engine named by its workflow id takes — `review`, `triage-findings` or
/// `audit` —, `None` for any other: the lists each kind's reading refuses any other key by, which
/// `cargo xtask check-skills` holds the skills' launch arguments to (realm @nick/craft, #945).
#[must_use]
pub fn taken(engine: &str) -> Option<Vec<&'static str>> {
    match engine {
        "review" => Some(review::taken()),
        "triage-findings" => Some(triage::taken()),
        "audit" => Some(audit::taken()),
        _ => None,
    }
}

/// The class an argument the engine does not take files.
pub const UNKNOWN_CLASS: &str = "an argument the engine does not take was refused, nothing ran";
/// The class a `repo` no agent can `cd` to files.
pub const REPO_CLASS: &str =
    "`repo` argument refused — not a path an agent can `cd` to, nothing ran";

/// The class of arguments that did not reach the binary as the JSON object the driver sent: its
/// hand-off garbled them, so the caller's arguments were never judged. The driver reads this class
/// as a lost step, never as a refused argument (`integrations/shared/cli-step-args.mjs`).
pub const UNREAD_CLASS: &str = "the engine's arguments did not reach the binary whole, nothing ran";

/// The object `text` holds, or why it is no engine's arguments: the driver hands on the object the
/// Workflow gave it, so anything else is its hand-off's fault, said apart from a refused argument.
///
/// # Errors
/// When `text` is not JSON, or holds no object.
pub fn parse(text: &str) -> Result<Obj, Refusal> {
    match craft_store::js::parse(text) {
        Ok(Js::Obj(o)) => Ok(o),
        Ok(other) => Err(not_an_object(&format!(
            "they are {}, not an object",
            other.compact()
        ))),
        Err(e) => Err(not_an_object(&format!("they are not JSON ({e})"))),
    }
}

fn not_an_object(why: &str) -> Refusal {
    Refusal::new(
        format!(
            "the engine's arguments did not reach the binary as one JSON object: {why}. Nothing ran — their hand-off garbled them, not the caller: launch the run again."
        ),
        UNREAD_CLASS,
    )
}

/// How the binary says a command and its engine arguments disagree: the driver chose the command,
/// and built its `--run`, from those same arguments, so only their hand-off can part them.
const GARBLED: &str =
    "Nothing ran — the hand-off garbled the command or its arguments, not the caller.";

/// The refusal of a command whose engine arguments ask for another `mode` than its own: a garbled
/// hand-off ([`UNREAD_CLASS`]), never the caller's argument.
#[must_use]
pub fn wrong_mode(engine: &str, asked: Mode, command: &str) -> Refusal {
    let asked = match asked {
        Mode::Start => "a new run",
        Mode::Resume => "a resumed run (run=)",
        Mode::Comment => "a finished run's findings published (run= with comment=true)",
        Mode::Gate => "the gate alone (gateOnly=true)",
    };
    Refusal::new(
        format!(
            "{engine}: its arguments ask for {asked}, which `{command}` does not run. {GARBLED}"
        ),
        UNREAD_CLASS,
    )
}

/// The refusal of a command given another run (`--run`) than its engine arguments name (`run=`):
/// a garbled hand-off ([`UNREAD_CLASS`]), never the caller's argument.
#[must_use]
pub fn other_run(engine: &str, named: &str, given: &std::path::Path, command: &str) -> Refusal {
    let quoted = |s: &str| serde_json::Value::from(s).to_string();
    Refusal::new(
        format!(
            "{engine}: its arguments name run={}, not the run `{command}` was given ({}). {GARBLED}",
            quoted(named),
            quoted(&given.to_string_lossy()),
        ),
        UNREAD_CLASS,
    )
}
