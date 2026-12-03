//! The run record of an audit: its verdict, what it read and did not, its gate.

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
        gate_cut: false,
        dimensions: None,
        memory: None,
        phase: Phase::Done,
        pass: 2,
        tasks: Vec::new(),
        degraded: Vec::new(),
        notes: Vec::new(),
        stopped: None,
        recovered_stop: false,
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
        dimensions: Vec::new(),
        gone: crate::report::gone::Gone::default(),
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
        gate_cut: false,
        dimensions: None,
        memory: None,
        phase: Phase::Done,
        pass: 1,
        tasks: Vec::new(),
        degraded: Vec::new(),
        notes: Vec::new(),
        stopped: None,
        recovered_stop: false,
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
        dimensions: Vec::new(),
        gone: crate::report::gone::Gone::default(),
    };
    assert_eq!(run_record(&s, &sum)["runtime"], "claude-code");
    s.args.runtime = Some("pi".into());
    assert_eq!(run_record(&s, &sum)["runtime"], "pi");
}
