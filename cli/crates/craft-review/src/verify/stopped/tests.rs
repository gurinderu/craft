//! A stop mid-round takes a shared check's findings as the round's end takes them: each the
//! profile's whose part holds its file (realm @nick/craft, node #845).

use serde_json::{Value, json};

use super::stood;
use crate::agent::Model;
use crate::state::{RunState, STATE_VERSION, Task, TaskKind, TaskState};

/// A run started in `/r/web` of the repository `/r`, stopped in the lens rounds of a Rust and a
/// general track, the shared check of `errors` answered with `findings`, nothing pooled yet.
fn stopped_with(findings: &Value) -> RunState {
    let plan = json!({"sizeBucket": "small", "lenses": ["errors"], "maxRounds": 1, "verifyVotes": 1,
        "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "", "churn": [],
        "repoRules": [], "surfaceDropped": [], "lightSkipped": []});
    let mut run: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r/web", "top": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "m", "head": "h", "dirty": false,
                 "files": ["src/lib.rs", "web/app.ts"], "stat": "", "log": ""},
        "tracks": [{"profile": "rust", "files": ["src/lib.rs"], "plan": plan},
                   {"profile": "general", "files": ["web/app.ts"], "plan": plan}],
        "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    let mut t = Task::new(
        "lens-rust-errors-r1".into(),
        "lens:rust+general:errors r1".into(),
        String::new(),
        Model::Opus,
        json!({}),
        TaskKind::Lens {
            profile: "rust".into(),
            lens: "errors".into(),
            round: 1,
            slice: None,
            with: vec!["general".into()],
        },
    );
    t.state = TaskState::Answered;
    t.answer = Some(json!({"lens": "errors", "findings": findings}));
    run.tasks = vec![t];
    run
}

#[test]
fn a_stop_mid_round_gives_a_shared_checks_findings_to_their_owners() {
    let mut run = stopped_with(&json!([
        {"severity": "High", "title": "rs", "file": "/r/src/lib.rs", "line": 1},
        {"severity": "High", "title": "ts", "file": "/r/web/app.ts", "line": 1},
        {"severity": "High", "title": "dotted", "file": "./web/app.ts", "line": 2}
    ]));
    stood(&mut run);
    let mut got: Vec<(&str, &str)> = run
        .settled
        .iter()
        .map(|f| (f["title"].as_str().unwrap(), f["profile"].as_str().unwrap()))
        .collect();
    got.sort_unstable();
    assert_eq!(
        got,
        [("dotted", "general"), ("rs", "rust"), ("ts", "general")]
    );
}
