//! What the Claude Code driver saw of a round's tasks (`--observed`), as it ran each by its plan:
//! never a conclusion, only which agent each run was on and how it came back. A round's
//! observations a note step sent are kept in the run (`<run>/host-observed.json`) beside the notes
//! they gave, so the next submit, a resume's too, reads them whole. A round whose submit found
//! another process holding the run is set aside in a file of its own instead ([`set_aside`]),
//! which the next step that takes the observations under the lock folds in ([`taken`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::handoff::HandoffError;

/// One round's observations, in the order the driver saw them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observed {
    /// The driver's round, as its notes name it.
    pub round: u32,
    #[serde(default)]
    pub tasks: Vec<Event>,
}

/// Which agent a run was on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum On {
    /// The agent the plan named.
    Named,
    /// The default agent.
    Default,
}

/// How a run came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Got {
    Answered,
    /// It ended with no answer.
    Empty,
    /// It threw; the event's `said` is what.
    Threw,
    /// The task's deadline fired before it answered.
    Deadline,
    /// Not launched: too little of the deadline was left for it.
    Skipped,
}

/// One run of one task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub on: On,
    /// The agent the plan named — on the default agent, the one this run stands in for; `None`, a
    /// task the plan put on the default agent of itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// `None`: still running when the driver said it (a fallback, said as it begins).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub got: Option<Got>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

/// What names the observations a host sets aside (`crate::aside`).
pub(crate) const STEM: &str = "host-observed";

/// `<run>/host-observed.json`: the rounds' observations a note step sent, not yet submitted.
#[must_use]
pub fn file(dir: &Path) -> PathBuf {
    dir.join("host-observed.json")
}

/// The observations kept in the run; none when the file is missing or unreadable.
#[must_use]
pub fn kept(dir: &Path) -> Vec<Observed> {
    std::fs::read_to_string(file(dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Keeps `rounds` in the run in place of what it held; the file goes when there is none.
///
/// # Errors
/// When the file cannot be written.
pub fn keep(dir: &Path, rounds: &[Observed]) -> Result<(), HandoffError> {
    if rounds.is_empty() {
        forget(dir);
        return Ok(());
    }
    crate::claude::write_json(&file(dir), &rounds)
}

/// Forgets the kept observations once a submit took them.
pub fn forget(dir: &Path) {
    let _gone = std::fs::remove_file(file(dir));
}

/// Sets one round's observations aside in a file of its own, for a host holding no lock on the
/// run: its submit found another process holding it. The path it wrote.
///
/// # Errors
/// When the file cannot be written.
pub fn set_aside(dir: &Path, round: &Observed) -> Result<PathBuf, HandoffError> {
    crate::aside::write(dir, STEM, round)
}

/// `kept` with every round set aside folded in, in the order they were set aside, as [`merge`]
/// lays a round over the kept ones, and whether any was: each is taken under the run's lock, so
/// [`forget_taken`] removes it once the run's file holds it. A file that cannot be read is passed
/// over, and taken again next time.
#[must_use]
pub fn taken(dir: &Path, mut kept: Vec<Observed>) -> (Vec<Observed>, bool) {
    let files = crate::aside::take(dir, STEM);
    for f in &files {
        let round = std::fs::read_to_string(f)
            .ok()
            .and_then(|t| serde_json::from_str::<Observed>(&t).ok());
        kept = merge(kept, round);
    }
    (kept, !files.is_empty())
}

/// Forgets the rounds set aside that [`taken`] took, once the run's file holds them.
pub fn forget_taken(dir: &Path) {
    crate::aside::forget(dir, STEM);
}

/// `given` laid over `kept`: a task's run said again replaces the one said before in place, and a
/// new one follows, so the order stays the order the driver saw them in.
#[must_use]
pub fn merge(mut kept: Vec<Observed>, given: Option<Observed>) -> Vec<Observed> {
    let Some(given) = given else { return kept };
    let at = kept.iter().position(|r| r.round == given.round);
    let Some(round) = at.and_then(|i| kept.get_mut(i)) else {
        kept.push(given);
        return kept;
    };
    for e in given.tasks {
        match round
            .tasks
            .iter_mut()
            .find(|k| k.id == e.id && k.on == e.on)
        {
            Some(k) => *k = e,
            None => round.tasks.push(e),
        }
    }
    kept
}
