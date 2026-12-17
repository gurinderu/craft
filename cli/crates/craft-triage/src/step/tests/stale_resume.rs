//! A run another release handed a memory judge out for, resumed by this binary (realm @nick/craft,
//! node #987): a pending judge whose prompt this binary does not build is failed, not run again,
//! and asked anew; a finished run it cannot end again is refused naming its record, no release.

use serde_json::{Map, Value, json};

use super::super::halt::on_limit;
use super::{Unused, git_repo};
use crate::TriageError;
use crate::kind::TriageKind;
use crate::run::Args;
use crate::state::{self, Task};
use crate::step::{Said, StartOptions, start, submit};

/// A rule over the whole repository titled `title`.
fn rule(id: &str, title: &str) -> Value {
    json!({"id": id, "kind": "rule", "title": title, "scope": ".", "body": "b", "status": "active"})
}

/// The answer each pending task of the run in `dir` gets: one finding, accepted, planned, and
/// covered by the rule judge's first pair.
fn answers(dir: &std::path::Path) -> Map<String, Value> {
    let s = state::load(dir).unwrap();
    s.tasks
        .iter()
        .filter(|t| t.pending())
        .filter_map(|t| {
            let v = match &t.kind {
                TriageKind::GatherReport => json!({"source": "review", "findings": [{
                    "severity": "Medium", "title": "clone in a hot loop", "location": "src/a.rs:1",
                    "detail": "d", "proposed_fix": "f", "thread_id": ""}]}),
                TriageKind::Validate { finding } => json!({
                    "stable_id": finding, "verdict": "accept", "reason": "seen",
                    "fix_pointer": "fix", "premise_checked": "src/a.rs:1", "noise_class": 0,
                    "severity": "Medium"}),
                TriageKind::Plan => json!({"plan_markdown": "BODY", "summary": "SUM"}),
                TriageKind::RuleJudge { .. } => json!({"verdicts": [
                    {"pair": 0, "covered": true, "violates": false, "why": "under it"}]}),
                TriageKind::GatherPr | TriageKind::Recall { .. } | TriageKind::MatchJudge => {
                    return None;
                }
            };
            Some((t.id.clone(), v))
        })
        .collect()
}

/// A run over `[rule-long-300, rule-short]`, submitted until its rule judge is handed out, or
/// to its end when `to_end`.
fn started(to_end: bool) -> (tempfile::TempDir, tempfile::TempDir) {
    let (repo, dir) = (git_repo(), tempfile::tempdir().unwrap());
    let list = vec![
        rule("rule-long-300", &"clones are never fine here ".repeat(12)),
        rule("rule-short", "clones are fine in tests"),
    ];
    let args = Args {
        report: "/r.md".into(),
        prior_decisions: Some(Ok(Value::Array(list))),
        no_recall: true,
        craft_version: "0.67.0".into(),
        ..Args::default()
    };
    let opts = StartOptions {
        cwd: repo.path().into(),
        run_dir: dir.path().into(),
        args,
    };
    let mut step = start(&opts, &Unused).unwrap();
    for _ in 0..10 {
        let judging = state::load(dir.path())
            .unwrap()
            .tasks
            .iter()
            .any(|t| t.pending() && t.kind.read_by_prompt());
        if step["done"] == Value::Bool(true) || (judging && !to_end) {
            return (repo, dir);
        }
        step = submit(
            dir.path(),
            Some(&answers(dir.path())),
            &Said::default(),
            &Unused,
        )
        .unwrap();
    }
    panic!("the run did not reach its rule judge");
}

/// The run in `dir` as another release left it: its rule judge's prompt the one that release
/// built, stopped on the host's limit when `pending`.
fn as_another_release_left_it(dir: &std::path::Path, pending: bool) {
    let mut s = state::load(dir).unwrap();
    let judge = s
        .tasks
        .iter_mut()
        .find(|t| t.kind.read_by_prompt())
        .unwrap();
    judge.prompt = "the rule judge's prompt over [rule-short] alone".into();
    if pending {
        on_limit(&mut s, "usage limit");
    }
    state::save(dir, &s).unwrap();
}

fn judges(dir: &std::path::Path) -> Vec<Task> {
    let s = state::load(dir).unwrap();
    s.tasks
        .into_iter()
        .filter(|t| t.kind.read_by_prompt())
        .collect()
}

#[test]
fn a_resumed_pending_judge_this_binary_does_not_build_is_failed_and_asked_anew() {
    let (_repo, dir) = started(false);
    as_another_release_left_it(dir.path(), true);
    let step = submit(dir.path(), None, &Said::default(), &Unused).unwrap();
    let js = judges(dir.path());
    assert_eq!(js.len(), 2, "{js:?}");
    assert_eq!(
        js[0].state,
        craft_step::TaskState::Failed,
        "the stale one is not run"
    );
    assert!(js[1].pending() && js[1].id == "rule-judge-again2");
    assert!(
        js[1].prompt.contains("rule-long-300"),
        "asked over this list"
    );
    let handed: Vec<&str> = step["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["id"].as_str())
        .collect();
    assert_eq!(handed, ["rule-judge-again2"], "{step}");
}

#[test]
fn a_resumed_pending_judge_this_binary_builds_is_handed_out_as_it_was() {
    let (_repo, dir) = started(false);
    let mut s = state::load(dir.path()).unwrap();
    on_limit(&mut s, "usage limit");
    state::save(dir.path(), &s).unwrap();
    let before = judges(dir.path());
    submit(dir.path(), None, &Said::default(), &Unused).unwrap();
    assert_eq!(judges(dir.path()), before);
}

#[test]
fn a_finished_run_this_binary_cannot_end_again_is_refused_naming_no_release_but_its_record() {
    let (_repo, dir) = started(true);
    let mut s = state::load(dir.path()).unwrap();
    s.args.record = Some(crate::run::Recording::default());
    state::save(dir.path(), &s).unwrap();
    as_another_release_left_it(dir.path(), false);
    let resumed = Said {
        resume: true,
        ..Said::default()
    };
    let e = submit(dir.path(), None, &resumed, &Unused).unwrap_err();
    assert!(matches!(e, TriageError::OtherJudges(_)), "{e}");
    let said = e.to_string();
    assert!(!said.contains("0.67.0"), "names no release: {said}");
    assert!(!said.contains("resume it with"), "{said}");
    assert!(
        said.contains("finished by a release that built its memory judges' prompts otherwise"),
        "{said}"
    );
    let record = dir.path().join("record.json");
    assert!(
        said.ends_with(&record.display().to_string()) && record.is_file(),
        "{said}"
    );
}
