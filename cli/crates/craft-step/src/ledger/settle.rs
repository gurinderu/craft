//! A task's `settled` line, as it leaves the pending set: what it was for, how it ended, what it
//! was given and the findings its answer raised; the kind adds what only it knows ([`Extra`]).

use serde_json::{Map, Value};

use std::path::Path;

use super::{Line, Outcome, Raised, Settled, Size, append, file, now_ms};
use crate::kind::Kind;
use crate::task::{Task, TaskState};

/// What the kind adds to a task's line: the size of what it was given, and how it keys a finding.
pub struct Extra<'a> {
    pub size: Option<Size>,
    pub key: &'a dyn Fn(&Value) -> String,
}

/// The ids of the tasks of `tasks` still waiting for their answers.
#[must_use]
pub fn pending_ids<K: Kind>(tasks: &[Task<K>]) -> Vec<String> {
    tasks
        .iter()
        .filter(|t| t.pending())
        .map(|t| t.id.clone())
        .collect()
}

/// Appends a `settled` line for each of `tasks` a submit settled (`before`, the ids pending before
/// it), with no size and each finding keyed by `key`; the note to keep when the ledger could not be
/// written, never a failed submit.
#[must_use]
pub fn record<K: Kind>(
    dir: &Path,
    before: &[String],
    tasks: &[Task<K>],
    key: &dyn Fn(&Value) -> String,
) -> Option<String> {
    let extra = Extra { size: None, key };
    let lines: Vec<Line> = newly_settled(before, tasks)
        .into_iter()
        .map(|t| settled(t, &extra))
        .collect();
    unwritten(dir, &lines)
}

/// Appends `lines`; the note to keep when the ledger could not be written.
#[must_use]
pub fn unwritten(dir: &Path, lines: &[Line]) -> Option<String> {
    append(dir, lines).err().map(|e| {
        format!(
            "the task ledger {} could not be written: {e}",
            file(dir).display()
        )
    })
}

/// The tasks of `tasks` that were pending (their ids in `before`) and are pending no more.
#[must_use]
pub fn newly_settled<'t, K: Kind>(before: &[String], tasks: &'t [Task<K>]) -> Vec<&'t Task<K>> {
    tasks
        .iter()
        .filter(|t| !t.pending() && before.contains(&t.id))
        .collect()
}

fn outcome_of<K: Kind>(task: &Task<K>) -> Outcome {
    match (task.abandoned, task.state, task.retries) {
        (true, _, _) => Outcome::Abandoned,
        (false, TaskState::Answered, 0) => Outcome::Answered,
        (false, TaskState::Answered, _) => Outcome::Retried,
        (false, TaskState::Failed | TaskState::Pending, _) => Outcome::Died,
    }
}

/// The findings `answer` lists, counted by severity and keyed; `None` when it lists none at all.
fn raised(answer: Option<&Value>, key: &dyn Fn(&Value) -> String) -> Option<Raised> {
    let found = answer?.get("findings")?.as_array()?;
    let mut r = Raised::default();
    for f in found {
        let severity = f
            .get("severity")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown");
        *r.by_severity.entry(severity.to_owned()).or_insert(0) += 1;
        r.keys.push(key(f));
    }
    Some(r)
}

/// What a task was for: its kind's fields, its tag as `kind` when the kind does not say it.
fn task_of<K: Kind>(task: &Task<K>) -> Value {
    let mut fields = match serde_json::to_value(&task.kind) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    fields
        .entry("kind")
        .or_insert_with(|| Value::String(task.kind.tag().to_owned()));
    Value::Object(fields)
}

/// The `settled` line of `task`, with what the kind adds.
#[must_use]
pub fn settled<K: Kind>(task: &Task<K>, extra: &Extra<'_>) -> Line {
    let tier = serde_json::to_value(task.model)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let found = (task.state == TaskState::Answered)
        .then(|| raised(task.answer.as_ref(), extra.key))
        .flatten();
    Line::Settled(Settled {
        id: task.id.clone(),
        label: task.label.clone(),
        task: task_of(task),
        tier,
        outcome: outcome_of(task),
        retries: task.retries,
        prompt_bytes: u64::try_from(task.prompt.len()).unwrap_or(u64::MAX),
        size: extra.size,
        findings: found,
        at_ms: now_ms(),
    })
}
