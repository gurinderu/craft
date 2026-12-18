//! Past the rule judge's bound a High is judged with the findings a rule can cover (realm
//! @nick/craft, node #273): only a Critical, raised whatever the verdict, goes after them.

use serde_json::{Value, json};

use super::{Pairs, SENT_MAX, apply};
use crate::memory::{PriorDecision, RecordKind};

fn finding(file: &str, severity: &str) -> Value {
    json!({"severity": severity, "title": format!("defect in {file}"), "file": file, "line": 25, "tier": "confirmed", "why": "w"})
}

#[test]
fn past_the_bound_a_high_is_judged_with_the_mediums_and_a_critical_goes_last() {
    let mut findings: Vec<Value> = (0..SENT_MAX)
        .map(|i| finding(&format!("o{i}.rs"), "Medium"))
        .collect();
    findings.push(finding("c.rs", "Critical"));
    findings.push(finding("h.rs", "High"));
    let rule = PriorDecision {
        id: "rule-a".into(),
        kind: RecordKind::Rule,
        title: "clones are fine".into(),
        scope: ".".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    };
    let p = Pairs::new(&findings, &[rule], &[]);
    let sent: Vec<usize> = p.pairs().iter().take(SENT_MAX).map(|&(fi, _)| fi).collect();
    assert!(sent.contains(&(SENT_MAX + 1)), "the High is judged");
    assert!(!sent.contains(&SENT_MAX), "the Critical is cut");
}

#[test]
fn a_critical_read_through_javascripts_trim_is_raised_under_a_covering_rule() {
    let findings: Vec<Value> = ["\u{feff}Critical", " critical ", "\u{85}Critical"]
        .iter()
        .enumerate()
        .map(|(i, s)| finding(&format!("c{i}.rs"), s))
        .collect();
    let rule = PriorDecision {
        id: "rule-a".into(),
        kind: RecordKind::Rule,
        title: "defects are fine".into(),
        scope: ".".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    };
    let p = Pairs::new(&findings, &[rule], &[]);
    let verdicts: Vec<Value> = (0..p.pairs().len())
        .map(|i| json!({"pair": i, "covered": true, "violates": false, "why": "y"}))
        .collect();
    let out = apply(
        findings,
        &p,
        &[Some(json!({ "verdicts": verdicts }))],
        "why",
    );
    let severities = |list: &[Value]| -> Vec<String> {
        list.iter()
            .map(|f| f["severity"].as_str().unwrap().to_owned())
            .collect()
    };
    let mut raised = severities(&out.kept);
    raised.sort();
    assert_eq!(raised, [" critical ", "\u{feff}Critical"]);
    assert_eq!(severities(&out.covered), ["\u{85}Critical"]);
}

/// The notice naming the findings past the rule judge's bound when `focus` names the reviewed
/// paths, or none.
fn cut_notice(focus: &[String]) -> String {
    let findings: Vec<Value> = (0..=SENT_MAX)
        .map(|i| finding(&format!("o{i}.rs"), "Medium"))
        .collect();
    let rule = PriorDecision {
        id: "rule-a".into(),
        kind: RecordKind::Rule,
        title: "clones are fine".into(),
        scope: ".".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    };
    let p = Pairs::new(&findings, &[rule], focus);
    let out = apply(findings, &p, &[], "why");
    out.notices
        .into_iter()
        .find(|n| n.contains("past the rule judge's bound"))
        .unwrap()
}

#[test]
fn past_the_rule_bound_a_run_given_no_reviewed_paths_says_so() {
    let pathless = cut_notice(&[]);
    assert!(
        pathless.contains("pairs — no reviewed paths are given here, so judged first were the findings a rule can cover"),
        "{pathless}"
    );
    let paths = cut_notice(&["o0.rs".to_owned()]);
    assert!(
        paths.contains("pairs — judged first were the findings on the reviewed paths"),
        "{paths}"
    );
}

/// A rule of a title over 200 chars covers a finding, its note showing the title clipped and its
/// `ruleTitle` keeping all of it (realm @nick/craft, node #987).
#[test]
fn a_long_rule_title_is_clipped_in_the_covered_note_and_kept_whole_beside_it() {
    let title = format!("{}clones are fine", "in the request path ".repeat(12));
    let rule = PriorDecision {
        id: "rule-a".into(),
        kind: RecordKind::Rule,
        title: title.clone(),
        scope: ".".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    };
    let f = super::covered_as(&finding("a.rs", "Low"), &rule, "how", "why");
    let note = f["why"].as_str().unwrap();
    let clipped = super::judge::clip(&title, super::WHY_MAX);
    assert!(
        clipped.ends_with('…') && crate::js::len(&clipped) <= 201,
        "{clipped}"
    );
    assert!(
        note.contains(&format!("COVERED BY PROJECT RULE: {clipped} (rule rule-a)")),
        "{note}"
    );
    assert_eq!(f["ruleTitle"], title.as_str());
}

#[test]
fn low_and_info_findings_are_skipped_by_the_rule_judge_and_tasks_use_sonnet() {
    let rule = PriorDecision {
        id: "rule-a".into(),
        kind: RecordKind::Rule,
        title: "clones are fine".into(),
        scope: ".".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    };
    let only_low_info = vec![
        finding("a.rs", "Low"),
        finding("b.rs", "Info"),
        finding("c.rs", " low "),
        finding("d.rs", "\u{feff}info"),
    ];
    let skipped = Pairs::new(&only_low_info, std::slice::from_ref(&rule), &[]);
    assert!(skipped.pairs().is_empty());
    assert!(skipped.tasks(&only_low_info).unwrap().is_empty());
    let out = apply(only_low_info, &skipped, &[], "why");
    assert_eq!(out.kept.len(), 4);
    assert!(out.covered.is_empty() && out.notices.is_empty());

    let mixed = vec![
        finding("a.rs", "Low"),
        finding("b.rs", "Medium"),
        finding("c.rs", "High"),
        finding("d.rs", "Critical"),
        finding("e.rs", "Info"),
    ];
    let p = Pairs::new(&mixed, &[rule], &[]);
    assert_eq!(p.pairs(), [(1, 0), (2, 0), (3, 0)]);
    let tasks = p.tasks(&mixed).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].model, crate::agent::Model::Sonnet);
}

#[test]
fn rule_judge_prompt_deduplicates_shared_rules_and_findings() {
    let rules = vec![
        PriorDecision {
            id: "rule-1".into(),
            kind: RecordKind::Rule,
            title: "UNIQUE_RULE_ONE_MARKER ".repeat(10),
            scope: ".".into(),
            reason: "r".into(),
            ..PriorDecision::default()
        },
        PriorDecision {
            id: "rule-2".into(),
            kind: RecordKind::Rule,
            title: "UNIQUE_RULE_TWO_MARKER ".repeat(10),
            scope: ".".into(),
            reason: "r".into(),
            ..PriorDecision::default()
        },
    ];
    let findings = vec![
        finding("a.rs", "Medium"),
        finding("b.rs", "High"),
        finding("c.rs", "Medium"),
    ];
    let p = Pairs::new(&findings, &rules, &[]);
    assert_eq!(p.pairs().len(), 6);
    let asks = p.asks(&findings).unwrap();
    assert_eq!(asks.len(), 1);
    let prompt = &asks[0].prompt;
    assert_eq!(
        prompt.matches("UNIQUE_RULE_ONE_MARKER").count(),
        10,
        "rule-1 text appears once, not repeated across 3 findings"
    );
    assert_eq!(
        prompt.matches("UNIQUE_RULE_TWO_MARKER").count(),
        10,
        "rule-2 text appears once, not repeated across 3 findings"
    );
    assert_eq!(
        prompt.matches("defect in a.rs").count(),
        1,
        "finding a.rs appears once, not repeated across 2 rules"
    );
    assert!(prompt.contains(r#""pairs":[{"pair":0,"rule":0,"finding":0}"#));
}
