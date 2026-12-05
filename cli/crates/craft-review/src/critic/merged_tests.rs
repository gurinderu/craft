//! The same lens two critics admit, declared by one profile for both, is one check over their parts
//! (realm @nick/craft, node #845).

use serde_json::{Value, json};

use super::admit::followups;
use super::tests::{plan, run_with};
use super::*;
use crate::state::{Task, TaskState, Track};

/// A run of a Rust and a general track, each planned large over `errors`, and each critic naming
/// `money`.
fn two_critics() -> RunState {
    let mut run = run_with(&plan("large", false, &["errors"], &[]));
    let mut general = Track::new("general", vec!["web/app.ts".into()]);
    general.plan = Some(serde_json::from_value(plan("large", false, &["errors"], &[])).unwrap());
    run.tracks.push(general);
    run.tasks = ["rust", "general"]
        .iter()
        .map(|p| {
            let mut t = Task::new(
                format!("critic-{p}"),
                format!("critic:{p}"),
                String::new(),
                crate::agent::Model::Opus,
                json!({}),
                TaskKind::Critic {
                    profile: (*p).into(),
                },
            );
            t.state = TaskState::Answered;
            t.answer = Some(json!({"missingLenses": ["money"], "notes": "coverage complete"}));
            t
        })
        .collect();
    run
}

fn profiles() -> Vec<Profile> {
    vec![Profile::rust().unwrap(), Profile::load("general").unwrap()]
}

#[test]
fn a_lens_two_critics_admit_is_one_check_over_both_parts() {
    let mut run = two_critics();
    let lenses = followups(&mut run, &profiles()).unwrap();
    assert_eq!(lenses.len(), 1, "one check, not two");
    let t = &lenses[0];
    assert_eq!(
        (t.id.as_str(), t.label.as_str()),
        ("critic-lens-rust-money", "lens:rust+general:money (critic)")
    );
    assert_eq!(
        t.kind.lens_members(),
        Some(("money", vec!["rust", "general"]))
    );
    assert!(
        t.prompt.contains("-- '*.rs' ':(literal)web/app.ts'`"),
        "{}",
        t.prompt
    );
    assert_eq!(run.critic.lenses, ["rust:money", "general:money"]);
}

fn answered(findings: Option<Value>) -> RunState {
    let mut run = two_critics();
    let mut t = followups(&mut run, &profiles()).unwrap().remove(0);
    match findings {
        Some(f) => {
            t.state = TaskState::Answered;
            t.answer = Some(json!({"findings": f}));
        }
        None => t.state = TaskState::Failed,
    }
    run.tasks = vec![t];
    run
}

#[test]
fn a_checks_finding_is_the_profile_whose_part_holds_its_file_and_its_death_a_hole_for_each() {
    let mut run = answered(Some(json!([
        {"file": "web/app.ts", "line": 1, "title": "ts"},
        {"file": "src/lib.rs", "line": 1, "title": "rs"},
        {"file": "README.md", "line": 1, "title": "elsewhere"}
    ])));
    let got: Vec<(String, String)> = fresh(&mut run, &profiles())
        .iter()
        .map(|f| {
            (
                f["title"].as_str().unwrap().into(),
                f["profile"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [("ts", "general"), ("rs", "rust"), ("elsewhere", "rust")]
            .map(|(a, b)| (a.into(), b.into()))
    );
    let mut dead = answered(None);
    assert!(fresh(&mut dead, &profiles()).is_empty());
    assert_eq!(dead.not_run.len(), 2, "{:?}", dead.not_run);
    assert!(dead.not_run[0].starts_with("rust critic follow-up lens money"));
    assert!(dead.not_run[1].starts_with("general critic follow-up lens money"));
}

#[test]
fn a_checks_finding_is_its_owners_however_its_file_is_spelled() {
    let mut run = answered(Some(json!([
        {"file": "./web/app.ts", "line": 1, "title": "dotted"},
        {"file": "/r/web/app.ts", "line": 2, "title": "absolute"},
        {"file": "src/../web/app.ts", "line": 3, "title": "climbed"},
        {"file": "/elsewhere/web/app.ts", "line": 4, "title": "outside"}
    ])));
    let got: Vec<(String, String)> = fresh(&mut run, &profiles())
        .iter()
        .map(|f| {
            (
                f["title"].as_str().unwrap().into(),
                f["profile"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("dotted", "general"),
            ("absolute", "general"),
            ("climbed", "general"),
            ("outside", "rust")
        ]
        .map(|(a, b)| (a.into(), b.into()))
    );
}

#[test]
fn a_run_started_below_the_top_reads_a_checks_relative_path_from_there() {
    let mut run = answered(Some(json!([
        {"file": "./app.ts", "line": 1, "title": "dotted"},
        {"file": "web/app.ts", "line": 2, "title": "from the top"}
    ])));
    run.context.top = run.context.repo.clone();
    run.context.repo = format!("{}/web", run.context.top);
    let got: Vec<(String, String)> = fresh(&mut run, &profiles())
        .iter()
        .map(|f| {
            (
                f["title"].as_str().unwrap().into(),
                f["profile"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [("dotted", "general"), ("from the top", "general")].map(|(a, b)| (a.into(), b.into()))
    );
}

#[test]
fn different_lenses_or_one_declared_apart_are_checks_of_their_own() {
    let mut run = two_critics();
    run.tasks[1].answer = Some(json!({"missingLenses": ["maintainability"], "notes": ""}));
    let ids: Vec<String> = followups(&mut run, &profiles())
        .unwrap()
        .iter()
        .map(|t| t.label.clone())
        .collect();
    assert_eq!(
        ids,
        [
            "lens:rust:money (critic)",
            "lens:general:maintainability (critic)"
        ]
    );
    let mut run = two_critics();
    let mut apart = profiles();
    for l in &mut apart[0].lenses {
        if l.id == "money" {
            l.base = Some("rust".into());
        }
    }
    let ids: Vec<String> = followups(&mut run, &apart)
        .unwrap()
        .iter()
        .map(|t| t.label.clone())
        .collect();
    assert_eq!(
        ids,
        ["lens:rust:money (critic)", "lens:general:money (critic)"],
        "a lens Rust replaced is its own"
    );
}
