//! What the lenses set aside, taken from their answers as the round's findings are (realm
//! @nick/craft, node #874): each with its finding made a pooled one of its lens and round, so a
//! set-aside sent back goes to verification as that lens's finding.

use serde_json::{Map, Value, json};

use crate::memory::Memory;
use crate::rounds::Owners;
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

/// The round of a lens task, `None` for one the critic admitted.
fn round_of(kind: &TaskKind) -> Option<u32> {
    if let TaskKind::Lens { round, .. } = kind {
        return Some(*round);
    }
    None
}

impl Memory {
    /// Takes the `setAside` of every answered lens task of `tasks`, each with its lens named and
    /// its finding the profile's `owners` route it to, as the rounds route a finding of one check
    /// over several profiles' parts (realm @nick/craft, node #845).
    pub(crate) fn take_lens_aside(&mut self, tasks: &[Task], owners: &Owners) {
        for t in tasks.iter().filter(|t| t.state == TaskState::Answered) {
            let Some((lens, members)) = t.kind.lens_members() else {
                continue;
            };
            let round = round_of(&t.kind);
            let items = t.answer.as_ref().and_then(|a| a.get("setAside"));
            for item in items.and_then(Value::as_array).into_iter().flatten() {
                let file = crate::js::text(item.get("finding").and_then(|f| f.get("file")));
                let Some(profile) = owners.of(&file, &members).and_then(|i| members.get(i)) else {
                    continue;
                };
                let mut o = item.as_object().cloned().unwrap_or_default();
                o.insert("finding".into(), pooled(item, profile, lens, round));
                o.insert("lens".into(), json!(lens));
                // What its prompt showed, the only records it may cite (realm @nick/craft, #874).
                o.insert(super::SHOWN.into(), json!(t.marks.memory_shown));
                self.lens_aside.push(Value::Object(o));
            }
        }
    }
}
