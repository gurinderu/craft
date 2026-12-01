//! The pool gathered: the gate's seeds, then each answered lens's and dimension's findings.

use craft_step::TaskState;
use serde_json::{Map, Value};

use super::Pooled;
use crate::kind::AuditKind;
use crate::scout::Scouted;
use crate::state::Task;

/// The profile a dimension's finding in `file` is verified under: the one whose part holds the
/// file, else `rust` for a Rust dimension's and `general` for any other's.
fn profile_of(scout: &Scouted, dimension: &str, file: &str) -> String {
    let holds = |p: &&crate::scout::Part| {
        p.batches
            .iter()
            .any(|b| b.files.iter().any(|f| f.path == file))
    };
    match scout.parts.iter().find(holds) {
        Some(p) => p.profile.clone(),
        None if dimension.starts_with("rust-") => "rust".to_owned(),
        None => "general".to_owned(),
    }
}

/// Whether one of `later` answered dimension `name` again: only the latest answer's findings
/// stand, as [`crate::dimensions::said`] reads the latest that ran (realm @nick/craft, #714).
fn answered_later(later: &[Task], name: &str) -> bool {
    later.iter().any(|t| {
        t.state == TaskState::Answered
            && matches!(&t.kind, AuditKind::Dimension { name: n } if n == name)
    })
}

/// The gate's tool findings first, each its own `profile`'s — fixed at the start, so the indices
/// after them stay put — then the findings of every answered lens and dimension task, in task
/// order: a lens's naming its lens as its source when it names none, a dimension's always naming
/// the dimension, under the profile of its file in `scout`, superseded when a later task answered
/// that dimension again.
#[must_use]
pub fn pool(seeds: &[Value], tasks: &[Task], scout: &Scouted) -> Vec<Pooled> {
    let mut out: Vec<Pooled> = seeds
        .iter()
        .map(|f| Pooled {
            profile: f
                .get("profile")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            finding: f.clone(),
            superseded: false,
        })
        .collect();
    for (k, t) in tasks.iter().enumerate() {
        if t.state != TaskState::Answered {
            continue;
        }
        let (profile, source, forced) = match &t.kind {
            AuditKind::Lens { profile, lens, .. } => (Some(profile), lens, false),
            AuditKind::Dimension { name } => (None, name, true),
            AuditKind::Verify { .. }
            | AuditKind::Recall { .. }
            | AuditKind::Match
            | AuditKind::Rule => continue,
        };
        let superseded = forced && answered_later(tasks.get(k + 1..).unwrap_or_default(), source);
        let found = t.answer.as_ref().and_then(|a| a.get("findings"));
        for f in found.and_then(Value::as_array).into_iter().flatten() {
            let mut o: Map<String, Value> = f.as_object().cloned().unwrap_or_default();
            let unnamed = o
                .get("source")
                .and_then(Value::as_str)
                .is_none_or(str::is_empty);
            if forced || unnamed {
                o.insert("source".into(), Value::String(source.clone()));
            }
            let file = o.get("file").and_then(Value::as_str).unwrap_or_default();
            out.push(Pooled {
                profile: profile
                    .cloned()
                    .unwrap_or_else(|| profile_of(scout, source, file)),
                finding: Value::Object(o),
                superseded,
            });
        }
    }
    out
}
