use serde_json::{Value, json};

use crate::agent::Model;
use crate::memory::Memory;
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

#[test]
fn each_answered_lens_set_aside_is_taken_as_a_finding_of_its_lens_and_round() {
    let aside = json!({"record": "decision-1", "groundCheckedAt": "src/a.rs:3", "groundHolds": true,
        "intent": {"claim": "", "checkedAgainst": ""},
        "finding": {"severity": "Low", "title": "t", "file": "src/a.rs", "line": 3, "why": "w"}});
    let lens = TaskKind::Lens {
        profile: "rust".into(),
        lens: "errors".into(),
        round: 2,
        slice: None,
    };
    let critic = TaskKind::CriticLens {
        profile: "rust".into(),
        lens: "security".into(),
    };
    let answer = json!({"lens": "x", "findings": [], "setAside": [aside]});
    let tasks = [
        task(lens.clone(), answer.clone(), TaskState::Answered),
        task(lens, answer.clone(), TaskState::Failed),
        task(critic, answer.clone(), TaskState::Answered),
        task(TaskKind::Dedup, answer, TaskState::Answered),
    ];
    let mut m = Memory::default();
    m.take_lens_aside(&tasks);
    assert_eq!(m.lens_aside.len(), 2, "{:?}", m.lens_aside);
    let (first, second) = (&m.lens_aside[0], &m.lens_aside[1]);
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
