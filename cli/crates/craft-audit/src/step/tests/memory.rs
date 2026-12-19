//! Memory exercised through saved steps, real git anchors, report and record files.

use serde_json::{Value, json};

use super::{Fake, Scratch, answer, args, clean, found, git, ids, next, open, scratch};
use crate::kind::AuditKind;
use crate::state::{self, Args};
use crate::step::{Said, record_path, report_path};

mod aside;
mod form_rule;
mod gone;
mod judges;
mod policy;
mod recovery;
mod scope;

fn committed(files: &[&str]) -> (Scratch, String) {
    let s = scratch(files);
    git(
        &s.repo,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "commit",
            "-qm",
            "base",
        ],
    );
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(&s.repo)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let commit = String::from_utf8(out.stdout).unwrap().trim().to_owned();
    (s, commit)
}

fn record(file: &str, severity: &str, commit: &str) -> Value {
    json!({"kind": "decision", "title": format!("{severity} in {file}"), "scope": file,
        "body": "checked above", "date": "2026-11-01", "author": "Nick", "decidedBy": "human",
        "commit": commit, "line": 1, "status": "active"})
}

fn recalling() -> Args {
    Args {
        no_recall: false,
        ..args(None)
    }
}

fn finding(severity: &str, file: &str) -> Value {
    let mut f = super::finding(severity, file);
    if severity == "Medium" {
        f["harmLevel"] = json!("operator-recovery");
    }
    f
}

fn recalled(records: &[Value]) -> Value {
    json!({"decisions": records, "backend": "fixture", "why": "project store"})
}

/// Answer the first lens with the findings and the other lenses clean; recall separately.
fn lenses(s: &Scratch, step: &Value, findings: &[Value]) {
    let mut given = false;
    for task in step["tasks"].as_array().unwrap() {
        if task["kind"] == "lens" {
            answer(
                &s.run,
                task["id"].as_str().unwrap(),
                &found(if given { &[] } else { findings }),
            );
            given = true;
        }
    }
}

fn recall_answer(s: &Scratch, step: &Value, value: &Value) {
    let tasks: Vec<_> = step["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["kind"] == "recall")
        .collect();
    assert_eq!(tasks.len(), 1);
    answer(&s.run, tasks[0]["id"].as_str().unwrap(), value);
}

fn verify(s: &Scratch, w: &Fake, step: &Value, refuted: bool) -> Value {
    assert_eq!(step["phase"], "verify", "{step}");
    let saved = state::load(&s.run).unwrap();
    let pool = crate::pool::pool(&saved.seeds, &saved.tasks, &saved.scout);
    for task in saved.tasks.iter().filter(|t| t.pending()) {
        let AuditKind::Verify { findings, .. } = &task.kind else {
            panic!("{task:?}")
        };
        let verdicts: Vec<_> = findings
            .iter()
            .enumerate()
            .map(|(i, at)| {
                json!({
                    "index": i, "refuted": refuted, "citedLineMatches": true, "reachable": true,
                    "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": true,
                    "confirmedHarmLevel": pool[*at].finding["harmLevel"], "reason": "observed"
                })
            })
            .collect();
        answer(&s.run, &task.id, &json!({"verdicts": verdicts}));
    }
    next(&s.run, w, &Said::default())
}

fn judges(s: &Scratch, w: &Fake, mut step: Value) -> Value {
    for _ in 0..3 {
        if step["done"] == true {
            return step;
        }
        for id in ids(&step) {
            let value = if step["phase"] == "match" {
                json!({"verdicts": []})
            } else {
                json!({"verdicts": [{"pair": 0, "covered": true, "violates": false, "why": "the rule's class"}]})
            };
            answer(&s.run, &id, &value);
        }
        step = next(&s.run, w, &Said::default());
    }
    panic!("memory did not finish: {step}");
}

fn artifacts(s: &Scratch) -> (String, Value) {
    (
        std::fs::read_to_string(report_path(&s.run)).unwrap(),
        serde_json::from_str(&std::fs::read_to_string(record_path(&s.run)).unwrap()).unwrap(),
    )
}
