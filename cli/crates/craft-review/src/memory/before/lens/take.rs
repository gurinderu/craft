//! What the lenses set aside, taken from their answers as the round's findings are (realm
//! @nick/craft, node #874): each with its finding made a pooled one of its lens and round, so a
//! set-aside sent back goes to verification as that lens's finding.

use serde_json::{Map, Value, json};

use crate::memory::Memory;
use crate::state::{Task, TaskKind, TaskState};

/// `finding` of a lens's set-aside as the pool holds a finding of `lens` of `profile`, found in
/// `round` (`None`: by a lens the critic admitted): the fields a lens's finding carries that a
/// set-aside lacks left empty, the ground's place as where it was checked.
fn pooled(item: &Value, profile: &str, lens: &str, round: Option<u32>) -> Value {
    let mut f: Map<String, Value> = item
        .get("finding")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for k in ["fix", "blastRadius", "ruleId"] {
        f.entry(k).or_insert_with(|| json!(""));
    }
    let checked = item.get("groundCheckedAt").cloned().unwrap_or(json!(""));
    f.entry("whereChecked").or_insert(checked);
    f.insert("source".into(), json!(lens));
    f.insert("profile".into(), json!(profile));
    let Some(round) = round else {
        f.insert("foundBy".into(), json!("critic"));
        return Value::Object(f);
    };
    f.insert("foundInRound".into(), json!(round));
    crate::dedup::stamped(Value::Object(f), crate::dedup::LENS, Some(round))
}

/// The profile, lens and round of a lens task, `None` the round of one the critic admitted; `None`
/// for any other task.
fn lens_of(kind: &TaskKind) -> Option<(&str, &str, Option<u32>)> {
    if let TaskKind::Lens {
        profile,
        lens,
        round,
        ..
    } = kind
    {
        return Some((profile, lens, Some(*round)));
    }
    if let TaskKind::CriticLens { profile, lens } = kind {
        return Some((profile, lens, None));
    }
    None
}

impl Memory {
    /// Takes the `setAside` of every answered lens task of `tasks`, each with its lens named.
    pub(crate) fn take_lens_aside(&mut self, tasks: &[Task]) {
        for t in tasks.iter().filter(|t| t.state == TaskState::Answered) {
            let Some((profile, lens, round)) = lens_of(&t.kind) else {
                continue;
            };
            let items = t.answer.as_ref().and_then(|a| a.get("setAside"));
            for item in items.and_then(Value::as_array).into_iter().flatten() {
                let mut o = item.as_object().cloned().unwrap_or_default();
                o.insert("finding".into(), pooled(item, profile, lens, round));
                o.insert("lens".into(), json!(lens));
                self.lens_aside.push(Value::Object(o));
            }
        }
    }
}
