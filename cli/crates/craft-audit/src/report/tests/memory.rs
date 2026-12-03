//! Once the decision memory has sifted the settled findings — some set aside, the refuted moved
//! last — each unjudged finding is still named where it stands among them.

use craft_step::{Model, TaskState};
use serde_json::{Value, json};

use super::state;
use crate::kind::AuditKind;
use crate::memory::AuditMemory;
use crate::report::{Summary, summary};
use crate::scout::profiles;
use crate::state::{AuditState, Task};

fn answered(kind: AuditKind, answer: Value) -> Task {
    let mut t = Task::new(
        "t".into(),
        "t".into(),
        "p".into(),
        Model::Opus,
        json!({}),
        kind,
    );
    t.state = TaskState::Answered;
    t.answer = Some(answer);
    t
}

fn finding(sev: &str, title: &str, harm: &str) -> Value {
    json!({"severity": sev, "title": title, "file": "a.rs", "line": 1, "why": "w",
        "source": "safety", "harmLevel": harm})
}

/// A verifier of the pooled finding `at`, refuting it when `refuted`.
fn verifier(at: usize, refuted: bool) -> Task {
    answered(
        AuditKind::Verify {
            profile: "rust".into(),
            findings: vec![at],
        },
        json!({"verdicts": [{"index": 0, "refuted": refuted, "citedLineMatches": true,
            "reachable": true, "premiseSupported": !refuted, "behaviourIntended": false,
            "harmSupported": !refuted, "confirmedHarmLevel": "outage", "reason": "r"}]}),
    )
}

/// A run whose lens found `findings`, each judged by `verifiers`, its memory sifted complete:
/// each finding titled in `aside` set aside, the refuted moved last as the memory step does.
fn sifted(findings: &[Value], verifiers: Vec<Task>, aside: &[&str]) -> AuditState {
    let mut s = state(&["a.rs"]);
    let lens = AuditKind::Lens {
        profile: "rust".into(),
        lens: "safety".into(),
        batch: 0,
    };
    s.tasks = vec![answered(lens, json!({"findings": findings}))];
    s.tasks.extend(verifiers);
    let pool = crate::pool::pool(&s.seeds, &s.tasks, &s.scout);
    let all = crate::pool::settle(&pool, &s.tasks);
    let refuted = |f: &Value| f["tier"] == "refuted";
    let set_aside = |f: &&Value| aside.iter().any(|t| f["title"] == *t);
    let kept = all.iter().filter(|f| !refuted(f) && !set_aside(f));
    let mut m = AuditMemory {
        findings: kept
            .chain(all.iter().filter(|f| refuted(f)))
            .cloned()
            .collect(),
        complete: true,
        ..AuditMemory::default()
    };
    m.inner.set_aside = all.iter().filter(set_aside).cloned().collect();
    s.memory = Some(m);
    s
}

fn titles(found: &[&Value]) -> Vec<String> {
    found
        .iter()
        .map(|f| f["title"].as_str().unwrap().to_owned())
        .collect()
}

fn unjudged(sum: &Summary) -> Vec<String> {
    let at: Vec<&Value> = sum.unjudged.iter().map(|&i| &sum.settled[i]).collect();
    titles(&at)
}

#[test]
fn an_unjudged_finding_after_one_memory_set_aside_is_named_where_it_now_stands() {
    let s = sifted(
        &[
            finding("High", "aside", "outage"),
            finding("Medium", "unjudged", "text"),
            finding("High", "confirmed", "outage"),
        ],
        vec![verifier(0, false), verifier(2, false)],
        &["aside"],
    );
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(unjudged(&sum), ["unjudged"], "{sum:?}");
    assert!(
        titles(&sum.listed()).contains(&"unjudged".to_owned()),
        "{sum:?}"
    );
    assert!(sum.held().is_empty(), "{sum:?}");
    assert_eq!(sum.verdict, "Block (INCOMPLETE)", "{sum:?}");
}

#[test]
fn an_unjudged_finding_after_a_refuted_one_memory_moved_last_is_named_where_it_now_stands() {
    let s = sifted(
        &[
            finding("Medium", "refuted", "outage"),
            finding("Medium", "unjudged", "text"),
            finding("Low", "low", "text"),
        ],
        vec![verifier(0, true)],
        &[],
    );
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(unjudged(&sum), ["unjudged"], "{sum:?}");
    assert_eq!(titles(&sum.held()), ["low"], "{sum:?}");
}

#[test]
fn an_unjudged_finding_memory_set_aside_is_no_longer_unjudged() {
    let s = sifted(
        &[
            finding("Medium", "unjudged", "text"),
            finding("High", "confirmed", "outage"),
        ],
        vec![verifier(1, false)],
        &["unjudged"],
    );
    let sum = summary(&s, &profiles().unwrap());
    assert!(sum.unjudged.is_empty(), "{sum:?}");
    assert_eq!(titles(&sum.listed()), ["confirmed"], "{sum:?}");
}

#[test]
fn two_alike_unjudged_findings_are_each_named_at_a_place_of_their_own() {
    let alike = finding("Medium", "unjudged", "text");
    let s = sifted(&[alike.clone(), alike], Vec::new(), &[]);
    let sum = summary(&s, &profiles().unwrap());
    let mut at = sum.unjudged.clone();
    at.sort_unstable();
    assert_eq!(at, [0, 1], "{sum:?}");
    assert!(sum.held().is_empty(), "{sum:?}");
}

#[test]
fn a_form_rule_finding_an_older_binary_kept_uncapped_reads_at_medium_in_the_report_and_record() {
    let mut f = finding("High", "long", "repo-rule");
    f["repoRule"] = json!({"file": "AGENTS.md", "text": "no file over 150 lines", "form": true});
    let mut s = sifted(&[f], vec![verifier(0, false)], &[]);
    // As an older binary settled it: confirmed at High, before the form-rule cap.
    let m = s.memory.as_mut().unwrap();
    m.findings[0]["severity"] = json!("High");
    m.findings[0]
        .as_object_mut()
        .unwrap()
        .remove("lensSeverity");
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(sum.settled[0]["severity"], "Medium", "{}", sum.settled[0]);
    assert_eq!(sum.settled[0]["lensSeverity"], "High", "{}", sum.settled[0]);
    // Only one lens of the profile answered, so the run is also INCOMPLETE; never Block.
    assert_eq!(sum.verdict, "Warning (INCOMPLETE)");
    let md = crate::report::markdown(std::path::Path::new("/r"), &s, &sum, &[], false);
    assert!(md.contains("- **Medium** `a.rs:1` — long"), "{md}");
    assert!(!md.contains("**High**"), "{md}");
    let record = crate::record::run_record(&s, &sum);
    assert_eq!(record["findings"]["bySeverity"]["High"], 0, "{record}");
    assert_eq!(record["findings"]["bySeverity"]["Medium"], 1, "{record}");
}

#[test]
fn a_kept_finding_already_holding_its_lens_severity_keeps_it_when_capped() {
    let mut f = finding("Medium", "raised", "repo-rule");
    f["repoRule"] = json!({"file": "AGENTS.md", "text": "no file over 150 lines", "form": true});
    let mut s = sifted(&[f], vec![verifier(0, false)], &[]);
    let m = s.memory.as_mut().unwrap();
    m.findings[0]["severity"] = json!("High");
    m.findings[0]["lensSeverity"] = json!("Medium");
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(sum.settled[0]["severity"], "Medium", "{}", sum.settled[0]);
    assert_eq!(
        sum.settled[0]["lensSeverity"], "Medium",
        "{}",
        sum.settled[0]
    );
}

#[test]
fn a_kept_finding_the_cap_leaves_alone_gains_no_lens_severity() {
    let s = sifted(
        &[finding("High", "outage", "outage")],
        vec![verifier(0, false)],
        &[],
    );
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(sum.settled[0]["severity"], "High", "{}", sum.settled[0]);
    assert!(
        sum.settled[0].get("lensSeverity").is_none(),
        "{}",
        sum.settled[0]
    );
}
