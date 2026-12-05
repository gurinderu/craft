use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::agent::Model;
use crate::memory::Memory;
use crate::rounds::Owners;
use crate::state::{Task, TaskKind, TaskState};

fn task(kind: TaskKind, answer: Value, state: TaskState) -> Task {
    let mut t = Task::new(
        "t".into(),
        "t".into(),
        "p".into(),
        Model::Opus,
        json!({}),
        kind,
    );
    t.state = state;
    t.answer = Some(answer);
    t
}

/// A lens's set-aside of a Low finding at `file`.
fn aside(file: &str) -> Value {
    json!({"record": "decision-1", "groundCheckedAt": format!("{file}:3"), "groundHolds": true,
        "intent": {"claim": "", "checkedAgainst": ""},
        "finding": {"severity": "Low", "title": "t", "file": file, "line": 3, "why": "w"}})
}

/// `src/a.rs` the rust track's, `docs/a.md` the general track's, read from the top `/r`.
fn owners() -> Owners {
    let by_path = BTreeMap::from([
        ("src/a.rs".to_owned(), "rust".to_owned()),
        ("docs/a.md".to_owned(), "general".to_owned()),
    ]);
    Owners::new("/r", "/r", by_path)
}

#[test]
fn each_answered_lens_set_aside_is_taken_as_a_finding_of_its_lens_and_round() {
    let lens = TaskKind::Lens {
        profile: "rust".into(),
        lens: "errors".into(),
        round: 2,
        slice: None,
        with: Vec::new(),
    };
    let critic = TaskKind::CriticLens {
        profile: "rust".into(),
        lens: "security".into(),
        with: Vec::new(),
    };
    let answer = json!({"lens": "x", "findings": [], "setAside": [aside("src/a.rs")]});
    let mut shown = task(lens.clone(), answer.clone(), TaskState::Answered);
    shown.marks.memory_shown = vec!["decision-1".into()];
    let tasks = [
        shown,
        task(lens, answer.clone(), TaskState::Failed),
        task(critic, answer.clone(), TaskState::Answered),
        task(TaskKind::Dedup, answer, TaskState::Answered),
    ];
    let mut m = Memory::default();
    m.take_lens_aside(&tasks, &owners());
    assert_eq!(m.lens_aside.len(), 2, "{:?}", m.lens_aside);
    let (first, second) = (&m.lens_aside[0], &m.lens_aside[1]);
    // Each keeps what its own task's prompt showed: the critic's lens showed none.
    assert_eq!(first["shownRecords"], json!(["decision-1"]));
    assert_eq!(second["shownRecords"], json!([]));
    assert_eq!(
        (&first["lens"], &first["record"]),
        (&json!("errors"), &json!("decision-1"))
    );
    let f = &first["finding"];
    assert_eq!(
        (&f["source"], &f["profile"], &f["foundInRound"]),
        (&json!("errors"), &json!("rust"), &json!(2))
    );
    assert_eq!(
        (&f["whereChecked"], &f["fix"], &f["foundBy"]),
        (&json!("src/a.rs:3"), &json!(""), &json!("lens"))
    );
    assert_eq!(
        (&second["finding"]["source"], &second["finding"]["foundBy"]),
        (&json!("security"), &json!("critic"))
    );
    assert!(second["finding"].get("foundInRound").is_none());
}

#[test]
fn a_set_aside_of_one_check_over_several_parts_is_its_files_owners() {
    let shared = TaskKind::Lens {
        profile: "rust".into(),
        lens: "security".into(),
        round: 1,
        slice: None,
        with: vec!["general".into()],
    };
    let answer = json!({"lens": "security", "findings": [],
        "setAside": [aside("docs/a.md"), aside("src/a.rs"), aside("elsewhere/x")]});
    let mut m = Memory::default();
    m.take_lens_aside(&[task(shared, answer, TaskState::Answered)], &owners());
    let profiles: Vec<&Value> = m
        .lens_aside
        .iter()
        .map(|i| &i["finding"]["profile"])
        .collect();
    // A file in no member's part is the check's first member's, as the rounds route a finding.
    assert_eq!(
        profiles,
        [&json!("general"), &json!("rust"), &json!("rust")]
    );
}
