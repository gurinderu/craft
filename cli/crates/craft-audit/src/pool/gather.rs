//! The pool gathered: the gate's seeds, then each answered lens's and dimension's findings.

use craft_step::TaskState;
use serde_json::{Map, Value};

use super::Pooled;
use crate::dimensions::said::ran;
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

/// Whether one of `later` ran dimension `name` again: only the latest answer that ran stands, as
/// [`crate::dimensions::said`] counts it (realm @nick/craft, #714); a later answer that did not
/// run (its rubric unread) replaces nothing.
fn ran_later(later: &[Task], name: &str) -> bool {
    later.iter().any(|t| {
        matches!(&t.kind, AuditKind::Dimension { name: n } if n == name) && ran(t).is_some()
    })
}

/// What tells one dimension finding from another: its file, line and title.
type Key<'a> = (Option<&'a Value>, Option<&'a Value>, Option<&'a Value>);

fn key(f: &Value) -> Key<'_> {
    (f.get("file"), f.get("line"), f.get("title"))
}

/// The finding `f` of the task whose kind gave `profile` and `source`, pooled: a lens's naming
/// its lens when it names no source, a dimension's (`forced`) always naming the dimension, under
/// the profile of its file in `scout`.
fn pooled(
    f: &Value,
    profile: Option<&String>,
    source: &str,
    forced: bool,
    scout: &Scouted,
) -> Pooled {
    let mut o: Map<String, Value> = f.as_object().cloned().unwrap_or_default();
    let unnamed = o
        .get("source")
        .and_then(Value::as_str)
        .is_none_or(str::is_empty);
    if forced || unnamed {
        o.insert("source".into(), Value::String(source.to_owned()));
    }
    let file = o.get("file").and_then(Value::as_str).unwrap_or_default();
    Pooled {
        profile: profile
            .cloned()
            .unwrap_or_else(|| profile_of(scout, source, file)),
        finding: Value::Object(o),
        superseded: false,
    }
}

/// The gate's tool findings first, each its own `profile`'s — fixed at the start, so the indices
/// after them stay put — then the findings of every answered lens and dimension task, in task
/// order (see [`pooled`]). A dimension's findings are superseded when a later answer of that
/// dimension ran; a finding of an answer that did not run which repeats, by file, line and title,
/// one of that dimension still standing is superseded too, the earlier copy — the one a verifier
/// may have judged — kept.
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
    let mut standing: Vec<(&str, Key<'_>)> = Vec::new();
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
        let replaced = forced && ran_later(tasks.get(k + 1..).unwrap_or_default(), source);
        let partial = forced && ran(t).is_none();
        let found = t.answer.as_ref().and_then(|a| a.get("findings"));
        for f in found.and_then(Value::as_array).into_iter().flatten() {
            let mine = (source.as_str(), key(f));
            let repeat = partial && standing.contains(&mine);
            if forced && !replaced && !repeat {
                standing.push(mine);
            }
            let mut p = pooled(f, profile, source, forced, scout);
            p.superseded = replaced || repeat;
            out.push(p);
        }
    }
    out
}
