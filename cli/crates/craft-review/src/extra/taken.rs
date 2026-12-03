//! The extra lenses' answers taken, and their findings joined to the pool after the rounds.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{Extra, Failed};
use crate::rounds::key;
use crate::state::{RunState, Task, TaskKind, TaskState};

/// Takes the extra lenses' answers among `tasks`: each finding held for the pool, under `first`,
/// the run's first profile, its `source` `extra:<agent>`; each lens with none named failed — one
/// only the reviewer's allowed list names, the run not, with what its agent last wrote, by task id
/// in `said` (realm @nick/craft, node #844).
pub(crate) fn take(
    extra: &mut Extra,
    tasks: &[Task],
    first: &str,
    said: &BTreeMap<String, String>,
) {
    for t in tasks {
        let TaskKind::Extra { agent } = &t.kind else {
            continue;
        };
        let answer = t.answer.as_ref().filter(|_| t.state == TaskState::Answered);
        let Some(found) = answer
            .and_then(|a| a.get("findings"))
            .and_then(Value::as_array)
        else {
            let mut why = if t.refused.is_some() {
                "answered off-schema (no findings array)"
            } else {
                "returned nothing (an unknown agent type on some runtimes, or a dead agent)"
            }
            .to_owned();
            let wrote = said.get(&t.id).filter(|_| extra.listed_only(agent));
            if let Some(line) = wrote {
                why.push_str(&format!("; it last wrote `{}`", line.replace('`', "'")));
            }
            extra.failed.push(Failed {
                agent: agent.clone(),
                why,
            });
            continue;
        };
        extra.ran.push(agent.clone());
        for f in found {
            let mut f = f.as_object().cloned().unwrap_or_default();
            f.insert("source".into(), Value::String(format!("extra:{agent}")));
            f.insert("profile".into(), Value::String(first.to_owned()));
            f.insert("foundInRound".into(), Value::from(1));
            f.insert("foundBy".into(), Value::from("extra"));
            extra.found.push(Value::Object(f));
        }
    }
}

/// After the rounds: the held findings into the pool, each whose key it lacks; and each named lens
/// that did not run as a coverage gap.
pub(crate) fn join(run: &mut RunState) {
    for f in std::mem::take(&mut run.extra.found) {
        let k = key(&f);
        if !run.rounds.pool.iter().any(|g| key(g) == k) {
            run.rounds.pool.push(f);
        }
    }
    super::missed::file_gaps(run);
}
