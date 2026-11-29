//! The run record an audit files, one per finished pass, named `audit` among the store's workflow
//! records: its verdict, its findings' severity mix after verification, what it read and what it
//! did not, its mechanical gate, and what did not run.

use craft_review::gate::Status;
use serde_json::{Map, Value, json};

use crate::report::Summary;
use crate::state::AuditState;

/// The name the store files an audit's record under.
pub const NAME: &str = "audit";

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

/// The gate as the store's records carry it: its worst status — `fail`, `unknown`, `pass`, else
/// `nothing` —, each profile's track with its seeds, and why none ran when it was turned off;
/// null when no profile of the audit has one.
fn gate(s: &AuditState) -> Value {
    let g = &s.gate;
    if g.tracks.is_empty() && g.skipped.is_empty() {
        return Value::Null;
    }
    let has = |st: Status| g.tracks.iter().any(|t| t.status == st);
    let status = [Status::Fail, Status::Unknown, Status::Pass]
        .into_iter()
        .find(|st| has(*st))
        .map_or(
            if g.skipped.is_empty() {
                "nothing"
            } else {
                "skipped"
            },
            status_word,
        );
    let tracks: Vec<Value> = g
        .tracks
        .iter()
        .map(|t| json!({"profile": t.profile, "status": status_word(t.status), "seeds": t.seeds}))
        .collect();
    let mut out = json!({"status": status, "tracks": tracks});
    if let (false, Some(o)) = (g.skipped.is_empty(), out.as_object_mut()) {
        o.insert("skipped".into(), json!(g.skipped));
    }
    out
}

fn status_word(s: Status) -> &'static str {
    match s {
        Status::Pass => "pass",
        Status::Fail => "fail",
        Status::Unknown => "unknown",
        Status::Nothing => "nothing",
    }
}

/// What did not run: the gate turned off, every lens a red gate kept from running, the files left
/// unread, the findings at Medium and above left unjudged.
fn not_run(s: &AuditState, sum: &Summary) -> Vec<String> {
    let mut out = Vec::new();
    if !s.gate.skipped.is_empty() {
        out.push("audit:gate-skipped".to_owned());
    }
    for (profile, lenses) in &sum.gate.not_run {
        out.extend(
            lenses
                .iter()
                .map(|l| format!("audit:gate-red:{profile}:{l}")),
        );
    }
    if !sum.unread.is_empty() {
        out.push(format!("audit:unread-files:{}", sum.unread.len()));
    }
    if !sum.unjudged.is_empty() {
        out.push(format!("audit:unjudged-findings:{}", sum.unjudged.len()));
    }
    out
}

/// The record of the audit `s` as `sum` says it.
#[must_use]
pub fn run_record(s: &AuditState, sum: &Summary) -> Value {
    let [confirmed, suspected, refuted, unverified] = sum.tiers();
    let batches: usize = s.scout.parts.iter().map(|p| p.batches.len()).sum();
    json!({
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
            "unread": sum.unread.len(),
            "batches": batches,
            "jobs": sum.jobs,
            "answered": sum.answered,
            "tiers": {"confirmed": confirmed, "suspected": suspected, "refuted": refuted, "unverified": unverified},
            "heldUnverified": sum.held().len(),
        },
        "gate": gate(s),
        "notRun": not_run(s, sum),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::run_record;
    use crate::report::Summary;
    use crate::state::{Args, AuditState, Phase, STATE_VERSION};

    #[test]
    fn the_record_names_the_audit_its_verdict_what_it_left_unread_and_unjudged() {
        let s = AuditState {
            version: STATE_VERSION,
            cwd: "/r".into(),
            args: Args {
                craft_version: "9.9.9".into(),
                ..Args::default()
            },
            scout: crate::scout::Scouted::default(),
            gate: craft_review::gate::Gate::default(),
            seeds: Vec::new(),
            phase: Phase::Done,
            pass: 2,
            tasks: Vec::new(),
            degraded: Vec::new(),
            notes: Vec::new(),
            stopped: None,
        };
        let sum = Summary {
            verdict: "Block (INCOMPLETE)".into(),
            unread: vec!["a.rs".into()],
            jobs: 4,
            answered: 3,
            settled: vec![
                json!({"severity": "High", "tier": "confirmed"}),
                json!({"severity": "Medium", "tier": "unverified"}),
                json!({"severity": "High", "tier": "refuted"}),
            ],
            unjudged: vec![1],
            left: Vec::new(),
            gate: crate::report::GateSaid::default(),
        };
        let r = run_record(&s, &sum);
        assert_eq!(
            (r["kind"].clone(), r["name"].clone()),
            (json!("workflow"), json!("audit"))
        );
        assert_eq!(r["verdict"], "Block (INCOMPLETE)");
        assert_eq!(r["craftVersion"], "9.9.9");
        assert_eq!(r["findings"]["total"], 2);
        assert_eq!(r["findings"]["bySeverity"]["High"], 1);
        assert_eq!(r["findings"]["bySeverity"]["Medium"], 1);
        assert_eq!(r["findings"]["bySeverity"]["Critical"], 0);
        assert_eq!(r["audit"]["pass"], 2);
        assert_eq!(r["audit"]["tiers"]["refuted"], 1);
        assert_eq!(
            r["notRun"],
            json!(["audit:unread-files:1", "audit:unjudged-findings:1"])
        );
        let whole = Summary {
            unread: Vec::new(),
            settled: vec![json!({"severity": "Medium", "tier": "confirmed"})],
            unjudged: Vec::new(),
            ..sum
        };
        assert_eq!(run_record(&s, &whole)["notRun"], json!([]));
    }

    #[test]
    fn the_record_names_the_native_host_that_started_it_and_claude_code_otherwise() {
        let mut s = AuditState {
            version: STATE_VERSION,
            cwd: "/r".into(),
            args: Args::default(),
            scout: crate::scout::Scouted::default(),
            gate: craft_review::gate::Gate::default(),
            seeds: Vec::new(),
            phase: Phase::Done,
            pass: 1,
            tasks: Vec::new(),
            degraded: Vec::new(),
            notes: Vec::new(),
            stopped: None,
        };
        let sum = Summary {
            verdict: "Approve".into(),
            unread: Vec::new(),
            jobs: 0,
            answered: 0,
            settled: Vec::new(),
            unjudged: Vec::new(),
            left: Vec::new(),
            gate: crate::report::GateSaid::default(),
        };
        assert_eq!(run_record(&s, &sum)["runtime"], "claude-code");
        s.args.runtime = Some("pi".into());
        assert_eq!(run_record(&s, &sum)["runtime"], "pi");
    }
}
