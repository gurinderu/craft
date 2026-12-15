use serde_json::{Value, json};

use super::*;
use crate::TaskState;
use crate::test_kind::{Plain, task};

fn key(f: &Value) -> String {
    f.get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn extra(size: Option<Size>) -> Extra<'static> {
    Extra { size, key: &key }
}

fn settled_of(line: Line) -> Settled {
    let Line::Settled(s) = line else {
        panic!("not a settled line: {line:?}");
    };
    s
}

#[test]
fn every_line_reads_back_as_written_and_unknown_stays_null() {
    let dir = tempfile::tempdir().unwrap();
    let attempt = |tokens| {
        Line::Attempt(Attempt {
            id: "t".into(),
            label: "lens".into(),
            backend: "codex".into(),
            tier: "opus".into(),
            model: None,
            host_version: None,
            default_model: None,
            agent: None,
            body: None,
            models: Vec::new(),
            tokens,
            cost_usd: None,
            got: "answered".into(),
            at_ms: Some(1),
        })
    };
    let known = Tokens {
        input: 1,
        output: 2,
        cache_read: 3,
        cache_write: 4,
        total: 10,
    };
    let mut t = task();
    t.state = TaskState::Answered;
    t.answer = Some(json!({"ok": true}));
    let lines = vec![
        attempt(None),
        attempt(Some(known)),
        settled(&t, &extra(None)),
        Line::Verified(Verified::default()),
    ];
    append(dir.path(), &lines[..2]).unwrap();
    append(dir.path(), &lines[2..]).unwrap();
    let text = std::fs::read_to_string(file(dir.path())).unwrap();
    let first: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(first["tokens"], Value::Null, "unknown is null, never 0");
    assert_eq!(first["type"], "attempt");
    let read = read(dir.path()).unwrap();
    assert_eq!(read, Read { lines, skipped: 0 });
}

#[test]
fn a_run_without_a_ledger_reads_as_none_and_a_broken_line_is_counted() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read(dir.path()).unwrap(), Read::default());
    append(dir.path(), &[]).unwrap();
    assert!(!file(dir.path()).exists(), "nothing to say writes no file");
    std::fs::write(
        file(dir.path()),
        "not json\n{\"type\":\"verified\",\"tiers\":{}}\n\n",
    )
    .unwrap();
    let read = read(dir.path()).unwrap();
    assert_eq!((read.lines.len(), read.skipped), (1, 1));
}

#[test]
fn a_tasks_outcome_says_how_it_left_the_pending_set() {
    let mut t = task();
    t.state = TaskState::Answered;
    let outcome = |t: &crate::Task<_>| settled_of(settled(t, &extra(None))).outcome;
    assert_eq!(outcome(&t), Outcome::Answered);
    t.retries = 1;
    assert_eq!(outcome(&t), Outcome::Retried);
    t.state = TaskState::Failed;
    assert_eq!(outcome(&t), Outcome::Died);
    t.abandoned = true;
    assert_eq!(outcome(&t), Outcome::Abandoned);
}

#[test]
fn the_line_carries_the_kind_the_tier_the_size_and_the_raised_findings() {
    let mut t = task();
    t.state = TaskState::Answered;
    t.answer = Some(json!({"findings": [
        {"severity": "High", "title": "a"},
        {"severity": "High", "title": "b"},
        {"severity": "Low", "title": "c"},
        {"title": "d"}
    ]}));
    let size = Size {
        files: 2,
        lines: Some(40),
    };
    let s = settled_of(settled(&t, &extra(Some(size))));
    assert_eq!(s.task, json!({"kind": "plain"}));
    assert_eq!((s.tier.as_str(), s.prompt_bytes), ("haiku", 1));
    assert_eq!(s.size, Some(size));
    let found = s.findings.unwrap();
    assert_eq!(
        found.by_severity,
        [("High", 2), ("Low", 1), ("unknown", 1)]
            .map(|(k, n)| (k.to_owned(), n))
            .into()
    );
    assert_eq!(found.keys, ["a", "b", "c", "d"]);
    t.answer = Some(json!({"ok": true}));
    assert_eq!(settled_of(settled(&t, &extra(None))).findings, None);
    t.answer = Some(json!({"findings": []}));
    t.state = TaskState::Failed;
    assert_eq!(
        settled_of(settled(&t, &extra(None))).findings,
        None,
        "a task that died raised nothing it is counted for"
    );
}

#[test]
fn only_the_tasks_that_were_pending_and_are_no_more_are_newly_settled() {
    let mut a = task();
    a.id = "a".into();
    a.state = TaskState::Answered;
    let mut b = task();
    b.id = "b".into();
    let mut c = task();
    c.id = "c".into();
    c.state = TaskState::Failed;
    let tasks = [a, b, c];
    let ids: Vec<&str> = newly_settled(&["a".into(), "b".into()], &tasks)
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(ids, ["a"]);
}

#[test]
fn a_submits_settled_tasks_are_recorded_and_a_ledger_that_cannot_be_written_is_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = task();
    let before = pending_ids(std::slice::from_ref(&t));
    assert_eq!(before, ["t"]);
    t.state = TaskState::Failed;
    assert_eq!(record(dir.path(), &before, &[t.clone()], &key), None);
    assert_eq!(read(dir.path()).unwrap().lines.len(), 1);
    let gone = dir.path().join("no-such-run");
    let note = record(&gone, &before, &[t], &key).unwrap();
    assert!(note.starts_with("the task ledger "), "{note}");
}

#[test]
fn the_line_carries_the_kinds_own_fields_and_the_clock_it_was_written_at() {
    let mut t = task();
    t.kind = Plain::Fielded { n: 3 };
    let s = settled_of(settled(&t, &extra(None)));
    assert_eq!(s.task, json!({"kind": "fielded", "n": 3}));
    // Written after 2026-01-01, as a clock reads it.
    assert!(
        s.at_ms.is_some_and(|ms| ms > 1_767_225_600_000),
        "{:?}",
        s.at_ms
    );
    assert!(now_ms().is_some_and(|ms| ms > 1_767_225_600_000));
}

#[test]
fn a_ledger_that_is_there_and_cannot_be_read_is_an_error_not_none() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(file(dir.path())).unwrap();
    read(dir.path()).unwrap_err();
}
