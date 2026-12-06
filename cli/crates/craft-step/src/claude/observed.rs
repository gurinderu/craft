//! What the Claude Code driver saw of a round's tasks (`--observed`), as it ran each by its plan:
//! never a conclusion, only which agent each run was on and how it came back. A round's
//! observations a note step sent are kept in the run (`<run>/host-observed.json`) beside the notes
//! they gave, so the next submit, a resume's too, reads them whole. A round whose submit found
//! another process holding the run is set aside in a file of its own instead ([`set_aside`]),
//! which the snapshot of the next step under the lock takes (`crate::aside::snapshot`) and that
//! step folds in ([`taken`]).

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

/// What the rounds a step took of those set aside come to.
#[derive(Debug, Default)]
pub struct Taken {
    /// The kept rounds with each one read added to them, as `add` adds a round: unlike [`merge`],
    /// a held outcome is kept.
    pub rounds: Vec<Observed>,
    /// Whether any was read.
    pub any: bool,
    /// A note for each file that could not be read: it stays in the run, said by every step.
    pub unread: Vec<String>,
}

/// `kept` with every round the step's snapshot took (`crate::aside::snapshot`) added, in the
/// order they were set aside ([`add`]); [`forget_taken`] removes each read once the run's file
/// holds it. A file that cannot be read is given its set-aside name back as the read fails
/// (`crate::aside::unread`), so it is never forgotten, and named in a note saying the run may be
/// weaker than said; the next step takes it again.
///
/// # Errors
/// When a file that cannot be read cannot be given its set-aside name back: it stays taken, and
/// the step fails here, so the next step reads it again. A note step or a driver's submit fails
/// before it keeps or forgets any observations; the kind's read of the notes
/// (`crate::noted::kept`, through `crate::claude::aside_notes`) fails after that submit already
/// kept the rounds it took in the run's own file and forgot their files, and before the kind's
/// step saves or forgets anything.
pub fn taken(dir: &Path, mut kept: Vec<Observed>) -> Result<Taken, HandoffError> {
    let mut t = Taken::default();
    for f in crate::aside::taken(dir, STEM) {
        match read_round(&f) {
            Ok(round) => {
                kept = add(kept, round);
                t.any = true;
            }
            Err(why) => t.unread.push(format!(
                "the observations of a round set aside in {} could not be read ({why}): that round may have run weaker than this run says",
                crate::aside::unread(&f)?.display()
            )),
        }
    }
    t.rounds = kept;
    Ok(t)
}

/// `aside`, a round set aside — perhaps another session's of the same number —, laid beside
/// `kept`, each run keyed as [`merge`] keys it, by its task and the agent it was on: a run the
/// round does not hold is added; one it holds with no outcome yet takes the set-aside run's
/// outcome; one it holds with an outcome keeps it — an answer is never replaced by a set-aside
/// timeout.
fn add(mut kept: Vec<Observed>, aside: Observed) -> Vec<Observed> {
    let Some(round) = kept.iter_mut().find(|r| r.round == aside.round) else {
        kept.push(aside);
        return kept;
    };
    for e in aside.tasks {
        match round
            .tasks
            .iter_mut()
            .find(|k| k.id == e.id && k.on == e.on)
        {
            Some(k) if k.got.is_none() => *k = e,
            Some(_) => {}
            None => round.tasks.push(e),
        }
    }
    kept
}

/// The round a file set aside holds, or why it cannot be read.
fn read_round(f: &Path) -> Result<Observed, String> {
    let text = std::fs::read_to_string(f).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Forgets the rounds the step took and [`taken`] read, once the run's file holds them; one it
/// could not read has its set-aside name back already, and stays for the next step.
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
