//! Past the rule judge's bound a High is judged with the findings a rule can cover (realm
//! @nick/craft, node #273): only a Critical, raised whatever the verdict, goes after them.

use serde_json::{Value, json};

use super::{Pairs, RuleScope, SENT_MAX, apply};
use crate::memory::{Memory, PriorDecision, RecordKind};
use crate::rereview::Chain;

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
    let p = Pairs::new(&findings, &[rule], &[], RuleScope::MediumPlus);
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
    let p = Pairs::new(&findings, &[rule], &[], RuleScope::MediumPlus);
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
    let p = Pairs::new(&findings, &[rule], focus, RuleScope::MediumPlus);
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
    let in_scope_rule = PriorDecision {
        id: "rule-a".into(),
        kind: RecordKind::Rule,
        title: "clones are fine".into(),
        scope: "src".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    };
    let other_scope_rule = PriorDecision {
        id: "rule-b".into(),
        kind: RecordKind::Rule,
        title: "tests may unwrap".into(),
        scope: "tests".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    };
    let rules = vec![in_scope_rule.clone(), other_scope_rule];
    let only_low_info = vec![
        finding("src/a.rs", "Low"),
        finding("src/b.rs", "Info"),
        finding("src/c.rs", " low "),
        finding("src/d.rs", "\u{feff}info"),
        finding("docs/e.rs", "Low"),
    ];
    let skipped = Pairs::new(&only_low_info, &rules, &[], RuleScope::MediumPlus);
    assert!(skipped.pairs().is_empty());
    assert!(skipped.tasks(&only_low_info).unwrap().is_empty());
    let out = apply(only_low_info.clone(), &skipped, &[], "why");
    assert_eq!(out.kept.len(), 5);
    assert!(out.covered.is_empty() && out.notices.is_empty());
    assert_eq!(
        out.notes,
        [
            "2 project rule(s) given, no Medium+ finding in their scope (4 Low/Info finding(s) skipped)"
        ]
    );

    // Out-of-scope Low findings keep the standard "no finding in their scope" note.
    let out_of_scope = vec![finding("docs/e.rs", "Low")];
    let none_in_scope = Pairs::new(&out_of_scope, &rules, &[], RuleScope::MediumPlus);
    let out = apply(out_of_scope, &none_in_scope, &[], "why");
    assert_eq!(
        out.notes,
        ["2 project rule(s) given, no finding in their scope"]
    );

    // RuleScope::All still includes Low/Info findings in scope.
    let all = Pairs::new(&only_low_info, &rules, &[], RuleScope::All);
    assert_eq!(all.pairs(), [(0, 0), (1, 0), (2, 0), (3, 0)]);

    let mixed = vec![
        finding("src/a.rs", "Low"),
        finding("src/b.rs", "Medium"),
        finding("src/c.rs", "High"),
        finding("src/d.rs", "Critical"),
        finding("src/e.rs", "Info"),
    ];
    let p = Pairs::new(&mixed, &[in_scope_rule], &[], RuleScope::MediumPlus);
    assert_eq!(p.pairs(), [(1, 0), (2, 0), (3, 0)]);
    let tasks = p.tasks(&mixed).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].model, crate::agent::Model::Sonnet);
}

#[test]
fn review_rule_pass_skips_low_and_info_while_open_rule_api_includes_them() {
    let rule = PriorDecision {
        id: "rule-a".into(),
        kind: RecordKind::Rule,
        title: "clones are fine".into(),
        scope: "src".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    };
    let findings = vec![finding("src/a.rs", "Low"), finding("src/b.rs", "Info")];

    // craft-review post-verification path (rule_tasks + cover) skips Low/Info.
    let mut review = Memory {
        decisions: vec![rule.clone()],
        ..Memory::default()
    };
    let mut chain = Chain::default();
    assert!(
        review
            .rule_tasks(&findings, &chain, &[])
            .unwrap()
            .is_empty()
    );
    assert_eq!(review.asked.ruled.as_deref(), Some([].as_slice()));
    let (mut settled, mut notes) = (findings.clone(), Vec::new());
    review.cover(&mut settled, &mut chain, &mut notes, (&[], &[]));
    assert_eq!(settled.len(), 2);
    assert!(review.set_aside.is_empty());
    assert_eq!(
        notes,
        [
            "project rules: 1 project rule(s) given, no Medium+ finding in their scope (2 Low/Info finding(s) skipped)"
        ]
    );

    // Calling cover directly without rule_tasks also skips Low/Info.
    let mut direct_review = Memory {
        decisions: vec![rule.clone()],
        ..Memory::default()
    };
    let (mut settled2, mut notes2) = (findings.clone(), Vec::new());
    let answer = json!({"verdicts": [
        {"pair": 0, "covered": true, "violates": false, "why": "ok"},
        {"pair": 1, "covered": true, "violates": false, "why": "ok"},
    ]});
    direct_review.cover(
        &mut settled2,
        &mut chain,
        &mut notes2,
        (&[Some(answer.clone())], &[]),
    );
    assert_eq!(settled2.len(), 2);
    assert!(direct_review.set_aside.is_empty());

    // Open Memory API (rule_asks + rule, used by craft-triage and craft-audit) includes Low/Info.
    let mut open = Memory {
        decisions: vec![rule.clone()],
        ..Memory::default()
    };
    let asks = open.rule_asks(&findings, &[]).unwrap();
    assert_eq!(asks.len(), 1);
    assert_eq!(
        open.asked.ruled.as_deref(),
        Some([(0, 0), (1, 0)].as_slice())
    );
    let covered = open.rule(
        findings.clone(),
        (&[Some(answer.clone())], &[]),
        "memoryNote",
    );
    assert!(covered.kept.is_empty());
    assert_eq!(covered.covered.len(), 2);

    // Calling rule directly without rule_asks also includes Low/Info.
    let mut direct_open = Memory {
        decisions: vec![rule],
        ..Memory::default()
    };
    let direct_covered = direct_open.rule(findings, (&[Some(answer)], &[]), "memoryNote");
    assert!(direct_covered.kept.is_empty());
    assert_eq!(direct_covered.covered.len(), 2);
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
    let p = Pairs::new(&findings, &rules, &[], RuleScope::MediumPlus);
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
