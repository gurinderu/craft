//! The memory records of a round as its read keeps them, for the shadow to tell from round to round
//! (realm @nick/craft, node #89).

use std::collections::BTreeSet;

use serde_json::json;
use sha2::{Digest, Sha256};

use super::Held;
use crate::memory::{Memory, PriorDecision, RecordKind, Slot};

/// Every record of the run's `memory`, recalled or passed, by id.
pub(super) fn all(memory: &Memory) -> Vec<Held> {
    let passed = memory.passed_keys();
    let mut held: Vec<Held> = memory.decisions.iter().map(|d| of(d, &passed)).collect();
    held.sort_by(|a, b| a.id.cmp(&b.id));
    held
}

/// `d` as a read keeps it, `passed` the keys of the launcher's records.
fn of(d: &PriorDecision, passed: &BTreeSet<String>) -> Held {
    let text = json!([
        d.title,
        d.reason,
        d.link,
        d.commit,
        d.tool_rule,
        d.overrides
    ]);
    let digest = Sha256::digest(text.to_string().as_bytes());
    Held {
        id: d.id.clone(),
        stores: d.stores.clone(),
        when: d.when.clone(),
        kind: d.kind.name().to_owned(),
        scope: d.scope.clone(),
        lens: if d.kind == RecordKind::Rule {
            d.lens.clone()
        } else {
            String::new()
        },
        deferred: d.deferred,
        text: digest.iter().map(|b| format!("{b:02x}")).collect(),
        passed: d.keys().any(|k| passed.contains(k)) || passed.contains(&d.id),
    }
}

/// The records over `file` among those the lenses were handed (`slot`), each as `all` keeps it.
pub(super) fn over(slot: &Slot, all: &[Held], file: &str) -> Vec<Held> {
    let mut held: Vec<Held> = slot
        .records
        .iter()
        .filter(|r| r.files.iter().any(|f| f == file))
        .map(|r| {
            all.iter()
                .find(|h| h.id == r.id)
                .cloned()
                .unwrap_or_else(|| Held {
                    id: r.id.clone(),
                    when: r.when.clone(),
                    kind: r.kind.name().to_owned(),
                    scope: r.scope.clone(),
                    lens: r.lens.clone(),
                    ..Held::default()
                })
        })
        .collect();
    held.sort_by(|a, b| a.id.cmp(&b.id));
    held
}
