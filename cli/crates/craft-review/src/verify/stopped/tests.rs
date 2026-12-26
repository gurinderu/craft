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

#[test]
fn stood_applies_floors_and_stamps_routed_skip_only_when_depth_skips_finding() {
    use crate::state::Phase;
    use crate::verify::{ROUTED_SKIP, Route, route_in};

    let findings = vec![
        json!({"file": "src/lib.rs", "line": 1, "ruleId": "SAF-001", "title": "saf low",
               "severity": "Low", "source": "errors", "why": "w"}),
        json!({"file": "src/lib.rs", "line": 2, "ruleId": "REC-001", "title": "floored low",
               "severity": "Low", "source": "reconciler", "why": "w",
               "deletionOrRecoveryPath": true, "harmLevel": "operator-recovery"}),
        json!({"file": "src/lib.rs", "line": 3, "ruleId": "INT-001", "title": "plain low",
               "severity": "Low", "source": "intent", "why": "w"}),
        json!({"file": "src/lib.rs", "line": 4, "ruleId": "ERR-003", "title": "medium bug",
               "severity": "Medium", "source": "errors", "why": "w"}),
    ];

    // 1. Pre-dedup stop in `Phase::Lenses` (via `cut_short`): BOTH path-floored `REC-001` Low and
    // weak-assertion `TST-001` Low are persisted at floored `Medium`, have no `routedSkip`, and
    // route to `Route::Batch` (not Skip) so `take_unjudged` picks them up and `clear_unverified`
    // cannot clear them.
    let mut lenses_stop = stopped_with(&json!([]));
    lenses_stop.light = true;
    lenses_stop.tasks[0].kind = TaskKind::Lens {
        profile: "rust".into(),
        lens: "reconciler".into(),
        round: 1,
        slice: None,
        with: vec![],
    };
    lenses_stop.tasks[0].answer = Some(json!({
        "lens": "reconciler",
        "findings": [{
            "file": "/r/src/lib.rs", "line": 2, "ruleId": "REC-001", "title": "floored low",
            "severity": "Low", "source": "reconciler", "why": "w",
            "deletionOrRecoveryPath": true, "harmLevel": "operator-recovery"
        }]
    }));
    let mut tests_task = Task::new(
        "lens-rust-tests-r1".into(),
        "lens:rust:tests r1".into(),
        String::new(),
        Model::Opus,
        json!({}),
        TaskKind::Lens {
            profile: "rust".into(),
            lens: "tests".into(),
            round: 1,
            slice: None,
            with: vec![],
        },
    );
    tests_task.state = TaskState::Answered;
    tests_task.answer = Some(json!({
        "lens": "tests",
        "findings": [{
            "file": "/r/src/lib.rs", "line": 5, "ruleId": "TST-001", "title": "weak floored low",
            "severity": "Low", "source": "tests", "why": "w",
            "testGap": "weak-assertion", "regression": "r", "harmLevel": "operator-recovery"
        }]
    }));
    lenses_stop.tasks.push(tests_task);
    stood(&mut lenses_stop);
    assert_eq!(lenses_stop.settled.len(), 2);
    for f in &lenses_stop.settled {
        assert_eq!(f["severity"], json!("Medium"), "{f}");
        assert!(f.get(ROUTED_SKIP).is_none(), "{f}");
        assert_ne!(route_in(f, true), Route::Skip, "{f}");
        assert_ne!(route_in(f, false), Route::Skip, "{f}");
    }

    // 2. Pre-verify stop (`Phase::Dedup`): at `light: true`, SAF-001 Low and plain Low get
    // `routedSkip: true`, while path-floored reconciler Low (raised to Medium!) and Medium do NOT;
    // at `light: false`, only plain Low gets `routedSkip: true`.
    for (light, expected) in [
        (true, [true, false, true, false]),
        (false, [false, false, true, false]),
    ] {
        let mut run = stopped_with(&json!([]));
        run.phase = Phase::Dedup;
        run.light = light;
        run.findings = findings.clone();
        stood(&mut run);
        let flags: Vec<bool> = run
            .settled
            .iter()
            .map(|f| f.get(ROUTED_SKIP) == Some(&json!(true)))
            .collect();
        assert_eq!(flags, expected, "Dedup light={light}: {:?}", run.settled);
        assert_eq!(run.settled[1]["severity"], json!("Medium"));
    }

    // 3. `Phase::Verify` stop stamps `routedSkip: true` on skipped Lows via `judged`, and leaves
    // open verifiable findings without `routedSkip`.
    let mut verify_stop = stopped_with(&json!([]));
    verify_stop.phase = Phase::Verify;
    verify_stop.light = true;
    verify_stop.findings = vec![findings[0].clone(), findings[3].clone()];
    stood(&mut verify_stop);
    assert_eq!(verify_stop.settled[0].get(ROUTED_SKIP), Some(&json!(true)));
    assert!(verify_stop.settled[1].get(ROUTED_SKIP).is_none());
}
