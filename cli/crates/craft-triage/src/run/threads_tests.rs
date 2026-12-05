//! Two review threads at one site under one title: each its own validator, each handed to the
//! plan with its finding (realm @nick/craft, node #887).

use craft_review::memory::{PriorDecision, Scope};
use craft_store::js::Js;
use serde_json::json;

use crate::kind::TriageKind;
use crate::run::{Answers, Args, Phase, Progress, run};

/// The PR's two threads, their validators when `judged`; nothing else answers.
struct TwoThreads {
    judged: bool,
}

impl Answers for TwoThreads {
    fn answer(&self, kind: &TriageKind) -> Option<Option<Js>> {
        let thread = |t: &str| {
            json!({"severity": "Medium", "title": "wrong", "location": "src/a.rs:1",
                "detail": t, "proposed_fix": "", "thread_id": t})
        };
        let v = match kind {
            TriageKind::GatherPr => {
                json!({"source": "github-pr", "findings": [thread("T1"), thread("T2")]})
            }
            TriageKind::Validate { finding } if self.judged => json!({
                "stable_id": finding, "verdict": "accept", "reason": "seen",
                "fix_pointer": "fix", "premise_checked": "src/a.rs:1", "noise_class": 0,
                "severity": "Medium"}),
            TriageKind::GatherReport
            | TriageKind::Validate { .. }
            | TriageKind::Recall { .. }
            | TriageKind::MatchJudge
            | TriageKind::RuleJudge { .. }
            | TriageKind::Plan => return None,
        };
        Some(Some(Js::from(&v)))
    }
}

fn none(_: &[&PriorDecision]) -> Scope {
    Scope::default()
}

fn args() -> Args {
    Args {
        pr: "3".into(),
        no_recall: true,
        ..Args::default()
    }
}

#[test]
fn each_thread_gets_its_own_validator() {
    let Progress::Asks(phase, asks) = run(&args(), &TwoThreads { judged: false }, &none).unwrap()
    else {
        panic!("no validator asked")
    };
    assert_eq!(phase, Phase::Validate);
    let ids: Vec<TriageKind> = asks.into_iter().map(|a| a.kind).collect();
    assert_eq!(
        ids,
        ["T1", "T2"].map(|t| TriageKind::Validate {
            finding: format!("github-pr::src/a.rs:1::wrong::{t}")
        })
    );
}

#[test]
fn the_plan_is_handed_each_threads_finding() {
    let Progress::Asks(phase, asks) = run(&args(), &TwoThreads { judged: true }, &none).unwrap()
    else {
        panic!("no plan asked")
    };
    assert_eq!(phase, Phase::Plan);
    let prompt = &asks[0].prompt;
    for t in ["T1", "T2"] {
        let said = format!("\"thread_id\": \"{t}\"");
        assert_eq!(prompt.matches(&said).count(), 1, "{t}: {prompt}");
    }
}
