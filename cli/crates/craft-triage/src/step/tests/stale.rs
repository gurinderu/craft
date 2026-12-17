//! A memory judge's answer is read only for the prompt it answered (realm @nick/craft, node
//! #987): a resume by a binary that builds another record list from the same records — one that
//! reads a title an earlier one refused — asks the judge again under an id of its own, and sets
//! nothing aside on the old verdicts; one that builds the same list reads them as they are.

use craft_review::memory::{PriorDecision, Scope};
use craft_step::TaskState;
use craft_store::js::Js;
use serde_json::{Value, json};

use super::super::advance::hand_out;
use super::super::answers::TaskAnswers;
use crate::kind::TriageKind;
use crate::run::{Answers, Args, Ask, Phase, Progress, run};
use crate::state::Task;

/// One finding in `src/a.rs`, validated and planned; the memory judges answer from `tasks`.
struct Judged<'a>(TaskAnswers<'a>);

impl Answers for Judged<'_> {
    fn answer(&self, kind: &TriageKind) -> Option<Option<Js>> {
        let v = match kind {
            TriageKind::GatherReport => json!({"source": "review", "findings": [{
                "severity": "Medium", "title": "clone in a hot loop", "location": "src/a.rs:1",
                "detail": "d", "proposed_fix": "f", "thread_id": ""}]}),
            TriageKind::Validate { finding } => json!({
                "stable_id": finding, "verdict": "accept", "reason": "seen",
                "fix_pointer": "fix", "premise_checked": "src/a.rs:1", "noise_class": 0,
                "severity": "Medium"}),
            TriageKind::Plan => json!({"plan_markdown": "BODY", "summary": "SUM"}),
            TriageKind::GatherPr | TriageKind::Recall { .. } => return None,
            TriageKind::MatchJudge | TriageKind::RuleJudge { .. } => return self.0.answer(kind),
        };
        Some(Some(Js::from(&v)))
    }

    fn answer_to(&self, kind: &TriageKind, prompt: &str) -> Option<Option<Js>> {
        if kind.read_by_prompt() {
            self.0.answer_to(kind, prompt)
        } else {
            self.answer(kind)
        }
    }
}

fn none(_: &[&PriorDecision]) -> Scope {
    Scope::default()
}

/// A rule over the whole repository titled `title`.
fn rule(id: &str, title: &str) -> Value {
    json!({"id": id, "kind": "rule", "title": title, "scope": ".", "body": "b", "status": "active"})
}

/// The launcher's records `list`, nothing recalled.
fn args(list: Vec<Value>) -> Args {
    Args {
        report: "/r.md".into(),
        prior_decisions: Some(Ok(Value::Array(list))),
        no_recall: true,
        ..Args::default()
    }
}

fn short() -> Value {
    rule("rule-short", "clones are fine in tests")
}

/// A rule whose 300-char title an earlier binary refused and this one reads.
fn long() -> Value {
    rule("rule-long-300", &"clones are never fine here ".repeat(12))
}

fn asks(a: &Args, tasks: &[Task]) -> (Phase, Vec<Ask>) {
    match run(a, &Judged(TaskAnswers(tasks)), &none).unwrap() {
        Progress::Asks(p, asks) => (p, asks),
        Progress::Done(_) => panic!("the run asked no agent"),
    }
}

/// The rule judge's task asked over `[short]`, answered "covered" for its one pair.
fn old_task() -> Task {
    let (phase, asked) = asks(&args(vec![short()]), &[]);
    assert_eq!(phase, Phase::Rules);
    let mut tasks = Vec::new();
    hand_out(&mut tasks, asked);
    let mut t = tasks.remove(0);
    t.state = TaskState::Answered;
    t.answer = Some(json!({"verdicts": [
        {"pair": 0, "covered": true, "violates": false, "why": "under it"}]}));
    t
}

/// How many findings the finished run's record says a rule covered.
fn covered(a: &Args, tasks: &[Task]) -> Value {
    let Progress::Done(f) = run(a, &Judged(TaskAnswers(tasks)), &none).unwrap() else {
        panic!("the run asked an agent again")
    };
    Value::try_from(&f.record).unwrap()["triage"]["sifted"]["covered"].clone()
}

#[test]
fn the_same_record_list_reads_the_judges_answer_as_it_was_asked() {
    assert_eq!(covered(&args(vec![short()]), &[old_task()]), json!(1));
}

#[test]
fn another_record_list_asks_the_judge_again_and_sets_nothing_aside_on_its_old_verdicts() {
    let mut tasks = vec![old_task()];
    let a = args(vec![long(), short()]);
    let (phase, asked) = asks(&a, &tasks);
    assert_eq!(phase, Phase::Rules, "the old covered verdict is not read");
    assert!(
        asked[0].prompt.contains("rule-long-300"),
        "asked over the new list"
    );
    hand_out(&mut tasks, asked);
    assert_eq!(tasks.len(), 2);
    assert_eq!(
        tasks[1].id,
        format!("{}-again2", tasks[0].id),
        "an id of its own"
    );
    assert!(tasks[1].pending());
    assert_eq!(
        tasks[0].state,
        TaskState::Answered,
        "the old answer is kept, unread"
    );
}

#[test]
fn a_pending_judge_asked_another_prompt_is_failed_not_run() {
    let mut tasks = vec![old_task()];
    tasks[0].state = TaskState::Pending;
    tasks[0].answer = None;
    let (_, asked) = asks(&args(vec![long(), short()]), &tasks);
    hand_out(&mut tasks, asked);
    assert_eq!(tasks[0].state, TaskState::Failed);
    let why = tasks[0].error.as_deref().unwrap_or_default();
    assert!(why.contains("asked again as rule-judge-again2"), "{why}");
}
