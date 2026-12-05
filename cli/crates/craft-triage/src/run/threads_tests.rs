//! Review threads at one site under one title: each its own validator and its own id whatever
//! else the batch holds, so a thread's prior verdict carries as threads come and go
//! (realm @nick/craft, node #887).

use craft_review::memory::{PriorDecision, Scope};
use craft_store::js::Js;
use serde_json::{Value, json};

use crate::kind::TriageKind;
use crate::run::{Answers, Args, Phase, Progress, run};

const BASE: &str = "github-pr::src/a.rs:1::wrong";

/// A batch of findings at one site under one title, one per thread given ('' a report finding),
/// their validators when `judged`; nothing else answers.
struct Batch {
    threads: &'static [&'static str],
    judged: bool,
}

impl Answers for Batch {
    fn answer(&self, kind: &TriageKind) -> Option<Option<Js>> {
        let report = self.threads.iter().all(|t| t.is_empty());
        let findings: Vec<Value> = self
            .threads
            .iter()
            .map(|t| {
                json!({"severity": "Medium", "title": "wrong", "location": "src/a.rs:1",
                    "detail": t, "proposed_fix": "", "thread_id": t})
            })
            .collect();
        let v = match kind {
            TriageKind::GatherPr if !report => json!({"source": "github-pr", "findings": findings}),
            TriageKind::GatherReport if report => json!({"source": "review", "findings": findings}),
            TriageKind::Validate { finding } if self.judged => json!({
                "stable_id": finding, "verdict": "accept", "reason": "seen",
                "fix_pointer": "fix", "premise_checked": "src/a.rs:1", "noise_class": 0,
                "severity": "Medium"}),
            TriageKind::GatherPr
            | TriageKind::GatherReport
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

/// A PR's triage (a report's when `report`), the prior ledger's rows a reject under each id.
fn args(report: bool, prior: &[&str]) -> Args {
    let row =
        |id: &&str| json!({"stable_id": id, "verdict": "reject", "reason": format!("was {id}")});
    Args {
        pr: if report { String::new() } else { "3".into() },
        report: if report {
            "/r.md".into()
        } else {
            String::new()
        },
        no_recall: true,
        prior_ledger: prior.iter().map(row).collect(),
        ..Args::default()
    }
}

fn of(t: &str) -> String {
    format!("{BASE}::{t}")
}

/// The findings a validator is asked about, or none when the run went on to the plan.
fn validators(a: &Args, threads: &'static [&'static str]) -> Vec<String> {
    let batch = Batch {
        threads,
        judged: false,
    };
    let Progress::Asks(phase, asks) = run(a, &batch, &none).unwrap() else {
        panic!("the run ended before its plan")
    };
    if phase == Phase::Plan {
        return Vec::new();
    }
    assert_eq!(phase, Phase::Validate);
    asks.into_iter()
        .map(|a| {
            let TriageKind::Validate { finding } = a.kind else {
                panic!("{:?} among the validators", a.kind)
            };
            finding
        })
        .collect()
}

/// The plan agent's prompt once every validator answered.
fn plan_prompt(a: &Args, threads: &'static [&'static str]) -> String {
    let Progress::Asks(Phase::Plan, asks) = run(
        a,
        &Batch {
            threads,
            judged: true,
        },
        &none,
    )
    .unwrap() else {
        panic!("no plan asked")
    };
    asks.into_iter().next().unwrap().prompt
}

/// The plan prompt's verdict row for `id` carries the prior row's reason `was`.
fn carried(prompt: &str, id: &str, was: &str) -> bool {
    let row = format!(
        "\"stable_id\": \"{id}\",\n    \"verdict\": \"reject\",\n    \"reason\": \"carried from prior run: was {was}\""
    );
    prompt.contains(&row)
}

#[test]
fn each_thread_gets_its_own_validator() {
    assert_eq!(
        validators(&args(false, &[]), &["T1", "T2"]),
        [of("T1"), of("T2")]
    );
}

#[test]
fn the_plan_is_handed_each_threads_finding() {
    let prompt = plan_prompt(&args(false, &[]), &["T1", "T2"]);
    for t in ["T1", "T2"] {
        let said = format!("\"thread_id\": \"{t}\"");
        assert_eq!(prompt.matches(&said).count(), 1, "{t}: {prompt}");
    }
}

#[test]
fn a_threads_verdict_carries_when_a_second_thread_comes_to_its_site() {
    let a = args(false, &[&of("T1")]);
    assert_eq!(validators(&a, &["T1"]), Vec::<String>::new());
    assert_eq!(validators(&a, &["T1", "T2"]), [of("T2")]);
    assert!(carried(
        &plan_prompt(&a, &["T1", "T2"]),
        &of("T1"),
        &of("T1")
    ));
}

#[test]
fn a_threads_verdict_carries_when_the_other_thread_is_resolved() {
    let a = args(false, &[&of("T1"), &of("T2")]);
    assert_eq!(validators(&a, &["T1", "T2"]), Vec::<String>::new());
    let prompt = plan_prompt(&a, &["T1"]);
    assert!(carried(&prompt, &of("T1"), &of("T1")), "{prompt}");
}

#[test]
fn a_plain_row_of_an_older_ledger_carries_onto_the_one_thread_of_its_site_only() {
    let a = args(false, &[BASE]);
    assert_eq!(validators(&a, &["T1"]), Vec::<String>::new());
    let prompt = plan_prompt(&a, &["T1"]);
    assert!(carried(&prompt, &of("T1"), BASE), "{prompt}");
    assert_eq!(validators(&a, &["T1", "T2"]), [of("T1"), of("T2")]);
}

#[test]
fn a_report_finding_without_a_thread_keeps_its_plain_id_and_carries_as_before() {
    const PLAIN: &str = "review::src/a.rs:1::wrong";
    assert_eq!(validators(&args(true, &[]), &[""]), [PLAIN]);
    let a = args(true, &[PLAIN]);
    assert_eq!(validators(&a, &[""]), Vec::<String>::new());
    assert!(carried(&plan_prompt(&a, &[""]), PLAIN, PLAIN));
    assert_eq!(validators(&args(true, &[&of("T1")]), &[""]), [PLAIN]);
}
