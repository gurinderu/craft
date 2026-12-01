//! A superseded dimension finding leaves the settled list, and each unjudged one is named where it
//! stands there, so a Low after it is still held apart.

use craft_step::{Model, TaskState};
use serde_json::json;

use super::{settled, state};
use crate::kind::AuditKind;
use crate::report::summary;
use crate::scout::profiles;
use crate::state::Task;

fn dimension(findings: &serde_json::Value) -> Task {
    let mut t = Task::new(
        "d".into(),
        "d".into(),
        "p".into(),
        Model::Opus,
        json!({}),
        AuditKind::Dimension {
            name: "architecture".into(),
        },
    );
    t.state = TaskState::Answered;
    t.answer = Some(json!({"findings": findings, "evidence": "Evidence: x"}));
    t
}

#[test]
fn an_unjudged_finding_is_counted_at_its_place_among_the_findings_that_stand() {
    let mut s = state(&["a.rs"]);
    s.tasks = vec![
        dimension(&json!([settled("High", "")])),
        dimension(&json!([settled("High", ""), settled("Low", "")])),
    ];
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(sum.settled.len(), 2);
    assert_eq!(sum.unjudged, [0]);
    assert_eq!(sum.held().len(), 1);
}
