//! The launcher's own recall (`--no-recall`, `--recall-degraded`): no recall agent asked, the
//! plan's memory line and degraded notes saying so.

use craft_review::memory::{PriorDecision, Scope};
use craft_store::js::Js;
use serde_json::json;

use crate::kind::TriageKind;
use crate::run::{Answers, Args, Phase, Progress, run};

/// The answers of a report with one finding in `src/a.rs`, its validator and the plan; no other
/// agent answers.
struct OneFinding;

impl Answers for OneFinding {
    fn answer(&self, kind: &TriageKind) -> Option<Option<Js>> {
        let v = match kind {
            TriageKind::GatherReport => json!({"source": "review", "findings": [{
                "severity": "Medium", "title": "wrong", "location": "src/a.rs:1",
                "detail": "d", "proposed_fix": "f", "thread_id": ""}]}),
            TriageKind::Validate { finding } => json!({
                "stable_id": finding, "verdict": "accept", "reason": "seen",
                "fix_pointer": "fix", "premise_checked": "src/a.rs:1", "noise_class": 0,
                "severity": "Medium"}),
            TriageKind::Plan => json!({"plan_markdown": "BODY", "summary": "SUM"}),
            TriageKind::GatherPr
            | TriageKind::Recall { .. }
            | TriageKind::MatchJudge
            | TriageKind::RuleJudge { .. } => {
                return None;
            }
        };
        Some(Some(Js::from(&v)))
    }
}

fn none(_: &[&PriorDecision]) -> Scope {
    Scope::default()
}

fn args(no_recall: bool, degraded: Option<&str>) -> Args {
    Args {
        report: "/r.md".into(),
        prior_decisions: Some(Ok(json!([{
            "id": "D-1", "kind": "decision", "title": "elsewhere", "scope": "other.py", "body": "b"}]))),
        no_recall,
        recall_degraded: degraded.map(str::to_owned),
        ..Args::default()
    }
}

fn plan(a: &Args) -> serde_json::Value {
    let Progress::Done(f) = run(a, &OneFinding, &none).unwrap() else {
        panic!("the run asked an agent no test answers")
    };
    serde_json::Value::try_from(&f.plan(&[])).unwrap()
}

#[test]
fn a_run_that_recalls_asks_its_recall_agent_after_the_gatherers() {
    let Progress::Asks(phase, asks) = run(&args(false, None), &OneFinding, &none).unwrap() else {
        panic!("no recall asked")
    };
    assert_eq!(phase, Phase::Recall);
    assert_eq!(asks.len(), 1);
}

#[test]
fn no_recall_asks_no_recall_agent_and_the_memory_line_says_the_launcher_asked_none() {
    let p = plan(&args(true, None));
    let line = p["memory"].as_str().unwrap();
    assert_eq!(
        line,
        "memory: none — not recalled — the launcher asked for none (--no-recall): only its own records apply; plus 1 passed by the launcher"
    );
    assert!(p.get("memoryDegraded").is_none(), "{p}");
}

#[test]
fn recall_degraded_reaches_the_plan_as_a_degraded_note() {
    let p = plan(&args(true, Some("iskron_search refused")));
    assert!(
        p["memory"]
            .as_str()
            .unwrap()
            .starts_with("memory: not read — not recalled — the launcher asked for none"),
        "{p}"
    );
    assert_eq!(
        p["memoryDegraded"],
        json!([
            "memory: the launcher's recall may not have read the whole store (iskron_search refused): only the records it handed on were applied"
        ])
    );
}

#[test]
fn recall_degraded_without_no_recall_changes_nothing() {
    let Progress::Asks(phase, _) = run(&args(false, Some("ignored")), &OneFinding, &none).unwrap()
    else {
        panic!("no recall asked")
    };
    assert_eq!(phase, Phase::Recall);
}

/// The recall names the pin the run saved when it started, not the one its repository pins when
/// the recall is asked: a resume after the line changed still asks the store the run began with
/// (realm @nick/craft, node #923).
#[test]
fn the_recall_names_the_pin_the_run_saved_not_one_read_again() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::write(
        repo.path().join("AGENTS.md"),
        "craft-memory: mcp iskron @nick/craft\n",
    )
    .unwrap();
    let a = Args {
        repo: repo.path().display().to_string(),
        memory_pin: Some(craft_review::memory::pin::Pinned {
            value: "harness".into(),
            from: "CRAFT_MEMORY".into(),
        }),
        memory_pin_read: true,
        ..args(false, None)
    };
    let Progress::Asks(Phase::Recall, asks) = run(&a, &OneFinding, &none).unwrap() else {
        panic!("no recall asked")
    };
    let prompt = &asks[0].prompt;
    assert!(
        prompt.contains("Backend: the project pins `harness` (CRAFT_MEMORY)"),
        "{prompt}"
    );
    assert!(!prompt.contains("pins `mcp iskron"), "{prompt}");
}
