//! The shape of each event on the stream (realm @nick/craft, node #506), every kind `Event` has
//! held to it: a kind added without its shape here fails, and so does one that is not written
//! yet named as unwritten.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use super::*;

/// The kinds `Sink::emitted` keeps off the stream: the run's monitor alone reads them.
const UNWRITTEN: [&str; 1] = ["task_identity"];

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

/// Each kind of event the stream carries, built here, and the line its doc names for it. Fields
/// of one type hold distinct values, so two that swapped their names on the wire would not
/// write the same line.
fn shown() -> Vec<(Event, Value)> {
    let s = |v: &str| v.to_owned();
    let mut events = vec![
        (
            Event::Log { line: s("run=/r") },
            json!({"type": "log", "line": "run=/r"}),
        ),
        (
            Event::Phase { name: s("lenses") },
            json!({"type": "phase", "name": "lenses"}),
        ),
        (
            Event::RunIdentified {
                run: s("/r"),
                repo: Some(s("/repo")),
            },
            json!({"type": "run_identified", "run": "/r", "repo": "/repo"}),
        ),
        (
            Event::Round {
                round: 2,
                phase: s("lenses"),
                tasks: 3,
            },
            json!({"type": "round", "round": 2, "phase": "lenses", "tasks": 3}),
        ),
        (
            Event::TaskStarted {
                id: s("t1"),
                label: s("lens a"),
                agent: Some(s("review-task")),
                model: Some(s("sonnet")),
                tier: s("opus"),
            },
            json!({"type": "task_started", "id": "t1", "label": "lens a", "agent": "review-task", "model": "sonnet", "tier": "opus"}),
        ),
        (
            Event::TaskFinished {
                id: s("t1"),
                tokens: Some(12),
                cost_usd: Some(0.5),
            },
            json!({"type": "task_finished", "id": "t1", "tokens": 12, "cost_usd": 0.5}),
        ),
        (
            Event::TaskFailed {
                id: s("t1"),
                reason: s("boom"),
            },
            json!({"type": "task_failed", "id": "t1", "reason": "boom"}),
        ),
        (
            Event::Degraded { note: s("n") },
            json!({"type": "degraded", "note": "n"}),
        ),
        (
            Event::UsageLimit { text: s("l") },
            json!({"type": "usage_limit", "text": "l"}),
        ),
        (
            Event::Task {
                key: 7,
                id: s("t1"),
                label: s("lens a"),
                agent: Some(s("review-task")),
                model: None,
                cwd: s("/repo"),
                prompt: s("p"),
            },
            json!({"type": "task", "key": 7, "id": "t1", "label": "lens a", "agent": "review-task", "model": null, "cwd": "/repo", "prompt": "p"}),
        ),
        (
            Event::TaskCancelled { key: 7 },
            json!({"type": "task_cancelled", "key": 7}),
        ),
    ];
    events.extend(ends());
    events
}

/// The last event of each kind of run, and its line.
fn ends() -> Vec<(Event, Value)> {
    let s = |v: &str| v.to_owned();
    vec![
        (
            Event::Result {
                verdict: s("INCOMPLETE"),
                report: Some(s("/r/report.md")),
                run: Some(s("/r")),
                findings: 0,
                finished: false,
                says_next: true,
                exit_code: 1,
            },
            json!({"type": "result", "verdict": "INCOMPLETE", "report": "/r/report.md", "run": "/r", "findings": 0, "finished": false, "says_next": true, "exit_code": 1}),
        ),
        (
            Event::TriageResult {
                plan_file: Some(s("/r/plan.json")),
                summary: Some(s("SUM")),
                run: Some(s("/r")),
                stopped: Some(json!({"cause": "limit", "text": "the limit"})),
                finished: true,
                says_next: false,
                exit_code: 0,
            },
            json!({"type": "triage_result", "plan_file": "/r/plan.json", "summary": "SUM", "run": "/r", "stopped": {"cause": "limit", "text": "the limit"}, "finished": true, "says_next": false, "exit_code": 0}),
        ),
        (
            Event::AuditResult {
                verdict: Some(s("Approve")),
                report: Some(s("/r/report.md")),
                unread: Some(json!({"count": 1, "file": "/r/unread.txt"})),
                unjudged: Some(2),
                run: Some(s("/r")),
                stopped: None,
                finished: false,
                says_next: true,
                exit_code: 1,
            },
            json!({"type": "audit_result", "verdict": "Approve", "report": "/r/report.md", "unread": {"count": 1, "file": "/r/unread.txt"}, "unjudged": 2, "run": "/r", "stopped": null, "finished": false, "says_next": true, "exit_code": 1}),
        ),
    ]
}

/// Each kind of event with a field its doc names `|null`, built here with every such field unset,
/// and the line its doc names for it: the key stays, written `null`, as a reader looks for it.
fn unset() -> Vec<(Event, Value)> {
    let s = |v: &str| v.to_owned();
    vec![
        (
            Event::RunIdentified {
                run: s("/r"),
                repo: None,
            },
            json!({"type": "run_identified", "run": "/r", "repo": null}),
        ),
        (
            Event::TaskStarted {
                id: s("t1"),
                label: s("lens a"),
                agent: None,
                model: None,
                tier: s("opus"),
            },
            json!({"type": "task_started", "id": "t1", "label": "lens a", "agent": null, "model": null, "tier": "opus"}),
        ),
        (
            Event::TaskFinished {
                id: s("t1"),
                tokens: None,
                cost_usd: None,
            },
            json!({"type": "task_finished", "id": "t1", "tokens": null, "cost_usd": null}),
        ),
        (
            Event::Task {
                key: 7,
                id: s("t1"),
                label: s("lens a"),
                agent: None,
                model: None,
                cwd: s("/repo"),
                prompt: s("p"),
            },
            json!({"type": "task", "key": 7, "id": "t1", "label": "lens a", "agent": null, "model": null, "cwd": "/repo", "prompt": "p"}),
        ),
        (
            Event::Result {
                verdict: s("INCOMPLETE"),
                report: None,
                run: None,
                findings: 0,
                finished: false,
                says_next: false,
                exit_code: 1,
            },
            json!({"type": "result", "verdict": "INCOMPLETE", "report": null, "run": null, "findings": 0, "finished": false, "says_next": false, "exit_code": 1}),
        ),
        (
            Event::TriageResult {
                plan_file: None,
                summary: None,
                run: None,
                stopped: None,
                finished: false,
                says_next: false,
                exit_code: 1,
            },
            json!({"type": "triage_result", "plan_file": null, "summary": null, "run": null, "stopped": null, "finished": false, "says_next": false, "exit_code": 1}),
        ),
        (
            Event::AuditResult {
                verdict: None,
                report: None,
                unread: None,
                unjudged: None,
                run: None,
                stopped: None,
                finished: false,
                says_next: false,
                exit_code: 1,
            },
            json!({"type": "audit_result", "verdict": null, "report": null, "unread": null, "unjudged": null, "run": null, "stopped": null, "finished": false, "says_next": false, "exit_code": 1}),
        ),
    ]
}

#[test]
fn every_event_has_the_shape_its_doc_names() {
    for (event, wire) in shown() {
        round_trip(&event, &wire);
    }
}

#[test]
fn an_unset_field_is_written_null_not_left_out() {
    let kind = |wire: &Value| wire["type"].as_str().unwrap().to_owned();
    let shown: BTreeSet<String> = shown().iter().map(|(_, wire)| kind(wire)).collect();
    let mut seen = BTreeSet::new();
    for (event, wire) in unset() {
        let kind = kind(&wire);
        assert!(shown.contains(&kind), "{kind} is shown set too");
        assert!(seen.insert(kind.clone()), "{kind} is shown unset once");
        round_trip(&event, &wire);
    }
}

#[test]
fn every_kind_of_event_has_its_shape_here_or_is_never_written() {
    let mut named: BTreeSet<String> = UNWRITTEN.map(str::to_owned).into();
    for (_, wire) in shown() {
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
    let event = Event::TaskIdentity {
        id: "t1".to_owned(),
        identity,
    };
    let kind = serde_json::to_value(&event).unwrap()["type"].clone();
    sent.insert(kind.as_str().unwrap().to_owned());
    assert!(
        sink.emitted(event),
        "{kind} is said taken, as a written one is"
    );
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
        &Event::result(Some(&step), None, (true, 0)),
        &json!({"type": "result", "verdict": "Approve", "report": "/r/report.md", "run": "/r", "findings": 2, "finished": true, "says_next": false, "exit_code": 0}),
    );
    round_trip(
        &Event::result(None, Some("/q".into()), (false, 1)),
        &json!({"type": "result", "verdict": "INCOMPLETE", "report": null, "run": "/q", "findings": 0, "finished": false, "says_next": false, "exit_code": 1}),
    );
}

#[test]
fn each_last_event_says_whether_its_answer_names_the_way_to_go_on() {
    for (event, mut wire) in unset()
        .into_iter()
        .filter(|(_, w)| w.get("says_next").is_some())
    {
        round_trip(&event.clone().saying_next(false), &wire);
        wire["says_next"] = json!(true);
        round_trip(&event.saying_next(true), &wire);
    }
    let log = Event::Log { line: "l".into() };
    assert_eq!(log.clone().saying_next(true), log);
}
