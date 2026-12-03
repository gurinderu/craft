//! The shape of each event on the stream (realm @nick/craft, node #506), every kind `Event` has
//! held to it: a kind added without its shape here fails, and so does one that is not written
//! yet named as unwritten.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use super::*;

/// The kinds `Sink::emitted` keeps off the stream: the run's monitor alone reads them.
const UNWRITTEN: [&str; 2] = ["task_identity", "run_identified"];

fn round_trip(event: &Event, wire: &Value) {
    let text = serde_json::to_string(event).unwrap();
    assert_eq!(&serde_json::from_str::<Value>(&text).unwrap(), wire);
    assert_eq!(&serde_json::from_str::<Event>(&text).unwrap(), event);
}

/// Every kind `Event` has, as serde names them: the kinds it says it expects when told one it
/// does not know — the enum's own list, not one kept beside it.
fn kinds() -> BTreeSet<String> {
    let said = serde_json::from_value::<Event>(json!({"type": ""}))
        .unwrap_err()
        .to_string();
    let (_, expected) = said
        .split_once("expected one of ")
        .unwrap_or_else(|| panic!("serde named no kinds: {said}"));
    expected
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The line of each kind of event the stream carries: an event read from it is written as it.
fn shown() -> Vec<Value> {
    vec![
        json!({"type": "log", "line": "run=/r"}),
        json!({"type": "phase", "name": "lenses"}),
        json!({"type": "round", "round": 2, "phase": "lenses", "tasks": 3}),
        json!({"type": "task_started", "id": "t1", "label": "lens a", "agent": "review-task", "model": null, "tier": "opus"}),
        json!({"type": "task_finished", "id": "t1", "tokens": 12, "cost_usd": 0.5}),
        json!({"type": "task_failed", "id": "t1", "reason": "boom"}),
        json!({"type": "degraded", "note": "n"}),
        json!({"type": "usage_limit", "text": "l"}),
        json!({"type": "task", "key": 7, "id": "t1", "label": "lens a", "agent": "review-task", "model": null, "cwd": "/repo", "prompt": "p"}),
        json!({"type": "task_cancelled", "key": 7}),
        json!({"type": "result", "verdict": "INCOMPLETE", "report": null, "run": "/r", "findings": 0, "exit_code": 1}),
        json!({"type": "triage_result", "plan_file": "/r/plan.json", "summary": "SUM", "run": "/r", "stopped": {"cause": "limit", "text": "the limit"}, "exit_code": 0}),
        json!({"type": "audit_result", "verdict": "Approve", "report": "/r/report.md", "unread": {"count": 1, "file": "/r/unread.txt"}, "unjudged": 1, "run": "/r", "stopped": null, "exit_code": 1}),
    ]
}

#[test]
fn every_event_has_the_shape_its_doc_names() {
    for wire in shown() {
        let event = serde_json::from_value::<Event>(wire.clone()).unwrap();
        round_trip(&event, &wire);
    }
}

#[test]
fn every_kind_of_event_has_its_shape_here_or_is_never_written() {
    let mut named: BTreeSet<String> = UNWRITTEN.map(str::to_owned).into();
    for wire in shown() {
        let kind = wire["type"].as_str().unwrap().to_owned();
        assert!(
            named.insert(kind.clone()),
            "{kind} is shown twice, or unwritten too"
        );
    }
    assert_eq!(
        named,
        kinds(),
        "each kind of event, shown here or named unwritten"
    );
}

#[test]
fn a_kind_named_unwritten_never_reaches_the_stream() {
    let kept = Arc::new(stream::Kept::new());
    let sink = Sink::with(true, 8, Duration::from_secs(5), stream::writing(&kept));
    let identity = craft_agent::Identity::default();
    let mut sent = BTreeSet::new();
    for event in [
        Event::TaskIdentity {
            id: "t1".to_owned(),
            identity,
        },
        Event::RunIdentified {
            run: "/r".to_owned(),
            repo: None,
        },
    ] {
        let kind = serde_json::to_value(&event).unwrap()["type"].clone();
        sent.insert(kind.as_str().unwrap().to_owned());
        assert!(
            sink.emitted(event),
            "{kind} is said taken, as a written one is"
        );
    }
    sink.finish();
    assert_eq!(
        sent,
        UNWRITTEN.map(str::to_owned).into(),
        "each kind named unwritten"
    );
    assert_eq!(kept.lines(), Vec::<String>::new(), "and nothing is written");
}

#[test]
fn the_result_reads_the_finished_step_or_says_incomplete() {
    let step =
        json!({"verdict": "Approve", "report": "/r/report.md", "run": "/r", "findings": [{}, {}]});
    round_trip(
        &Event::result(Some(&step), None, 0),
        &json!({"type": "result", "verdict": "Approve", "report": "/r/report.md", "run": "/r", "findings": 2, "exit_code": 0}),
    );
    round_trip(
        &Event::result(None, Some("/q".into()), 1),
        &json!({"type": "result", "verdict": "INCOMPLETE", "report": null, "run": "/q", "findings": 0, "exit_code": 1}),
    );
}
