//! The run record an audit files, one per finished pass, named `audit` among the store's workflow
//! records: its verdict, its findings' severity mix after verification, what it read and what it
//! did not, its mechanical gate, its dimensions, and what did not run.

use serde_json::{Map, Value, json};

use crate::report::Summary;
use crate::state::AuditState;

/// The name the store files an audit's record under.
pub const NAME: &str = "audit";

mod gate;
mod gone;

/// The severities a record counts, worst first.
const SEVERITIES: [&str; 5] = ["Critical", "High", "Medium", "Low", "Info"];

/// The settled findings' total and severity mix, refuted ones aside.
fn findings(sum: &Summary) -> Value {
    let standing: Vec<&Value> = sum
        .settled
        .iter()
        .filter(|f| f.get("tier").and_then(Value::as_str) != Some("refuted"))
        .collect();
    let mut by = Map::new();
    for s in SEVERITIES {
        let n = standing
            .iter()
            .filter(|f| f.get("severity").and_then(Value::as_str) == Some(s))
            .count();
        by.insert(s.to_owned(), json!(n));
    }
    json!({"total": standing.len(), "bySeverity": by})
}

/// What did not run: the gate turned off, every lens a red gate kept from running, the dimensions
/// turned off, each other dimension not run, the files left unread, the findings at Medium and
/// above left unjudged, and what this craft cannot run.
fn not_run(s: &AuditState, sum: &Summary) -> Vec<String> {
    let mut out = Vec::new();
    if !s.gate.skipped.is_empty() {
        out.push("audit:gate-skipped".to_owned());
    }
    if s.dimensions.as_ref().is_some_and(|d| d.skipped) {
        out.push("audit:dimensions-skipped".to_owned());
    } else {
        out.extend(
            sum.dimensions
                .iter()
                .filter(|d| d.not_run())
                .map(|d| format!("audit:dimension:{}", d.name)),
        );
    }
    for (profile, lenses) in &sum.gate.not_run {
        out.extend(
            lenses
                .iter()
                .map(|l| format!("audit:gate-red:{profile}:{l}")),
        );
    }
    let unread = sum.not_read();
    if unread > 0 {
        out.push(format!("audit:unread-files:{unread}"));
    }
    if !sum.unjudged.is_empty() {
        out.push(format!("audit:unjudged-findings:{}", sum.unjudged.len()));
    }
    out.extend(gone::not_run(sum));
    out
}

/// Each dimension as the record carries it: its name, `ran` with its findings, `not-run` or
/// `not-needed` with why.
fn dimensions(sum: &Summary) -> Value {
    use crate::dimensions::Status;
    sum.dimensions
        .iter()
        .map(|d| match &d.status {
            Status::Ran { findings } => {
                json!({"name": d.name, "status": "ran", "findings": findings})
            }
            Status::NotRun { why, .. } | Status::Unavailable { why } => {
                json!({"name": d.name, "status": "not-run", "why": why})
            }
            Status::NotNeeded { why } => {
                json!({"name": d.name, "status": "not-needed", "why": why})
            }
        })
        .collect()
}

/// The record of the audit `s` as `sum` says it.
#[must_use]
pub fn run_record(s: &AuditState, sum: &Summary) -> Value {
    let [confirmed, suspected, refuted, unverified] = sum.tiers();
    let batches: usize = s.scout.parts.iter().map(|p| p.batches.len()).sum();
    let mut record = json!({
        "schemaVersion": 1,
        "runtime": s.args.runtime.as_deref().unwrap_or("claude-code"),
        "craftVersion": s.args.craft_version,
        "kind": "workflow",
        "name": NAME,
        "verdict": sum.verdict,
        "findings": findings(sum),
        "nested": false,
        "via": null,
        "audit": {
            "pass": s.pass,
            "paths": s.args.paths,
            "tracked": s.scout.tracked,
            "audited": s.scout.audited(),
            "outside": s.scout.outside.len(),
            "unread": sum.not_read(),
            "batches": batches,
            "jobs": sum.jobs,
            "answered": sum.answered,
            "tiers": {"confirmed": confirmed, "suspected": suspected, "refuted": refuted, "unverified": unverified},
            "heldUnverified": sum.held().len(),
            "dimensions": dimensions(sum),
        },
        "gate": gate::record(s),
        "notRun": not_run(s, sum),
    });
    if let Some(m) = &s.memory
        && let Some(record) = record.as_object_mut()
    {
        record.insert("memory".into(), m.inner.source.record());
        if let Some(audit) = record.get_mut("audit").and_then(Value::as_object_mut) {
            audit.insert("decisions".into(), m.record());
        }
        record.insert(
            "memoryDegraded".into(),
            json!(m.inner.source.degraded_notes()),
        );
    }
    record
}

#[cfg(test)]
mod tests;
