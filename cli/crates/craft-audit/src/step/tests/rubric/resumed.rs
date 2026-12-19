//! A partial dimension resumed: only its latest answer's findings are pooled, verified and counted.

use super::*;
use crate::step::tests::RESUME;

fn vote() -> serde_json::Value {
    json!({"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true,
        "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false,
        "harmSupported": true, "confirmedHarmLevel": "outage", "reason": "reproduced"}]})
}

#[test]
fn a_resume_after_a_partial_dimension_verifies_and_counts_each_finding_once() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = crate::step::start(
        &crate::step::StartOptions {
            cwd: s.repo.clone(),
            run_dir: s.run.clone(),
            args: args(None),
            gate: None,
            dimensions: Some(crate::dimensions::DimensionSetup::default()),
        },
        &w,
    )
    .unwrap();
    for id in ids(&step) {
        let mut a = found(&[]);
        if id.starts_with("dimension-") {
            a["evidence"] = json!("Evidence: inspected the project");
        }
        if id == "dimension-1-architecture" {
            a["findings"] = json!([finding("High", "tool.py")]);
            a["rubricRead"] = json!([]);
        }
        answer(&s.run, &id, &a);
    }
    let verify = next(&s.run, &w, &Said::default());
    assert_eq!(ids(&verify).len(), 1, "{verify}");
    answer(&s.run, &ids(&verify)[0], &vote());
    let first = next(&s.run, &w, &Said::default());
    assert_eq!(first["verdict"], "Block (INCOMPLETE)", "{first}");
    let again = next(&s.run, &w, &RESUME);
    assert_eq!(ids(&again), ["dimension-2-architecture"], "{again}");
    let mut a = found(&[finding("High", "tool.py")]);
    a["evidence"] = json!("Evidence: inspected the project");
    answer(&s.run, "dimension-2-architecture", &a);
    let verify = next(&s.run, &w, &Said::default());
    assert_eq!(ids(&verify), ["verify-2-0"], "{verify}");
    let state = crate::state::load(&s.run).unwrap();
    let held = state.tasks.iter().find(|t| t.id == "verify-2-0").unwrap();
    assert!(
        matches!(&held.kind, crate::kind::AuditKind::Verify { findings, .. } if findings.len() == 1),
        "{:?}",
        held.kind
    );
    answer(&s.run, "verify-2-0", &vote());
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Block", "{done}");
    let calls = w.calls.borrow();
    let record = &calls.last().unwrap()["record"];
    assert_eq!(record["audit"]["tiers"]["confirmed"], 1, "{record}");
}
