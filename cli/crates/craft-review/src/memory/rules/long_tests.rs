//! A rule's title reaches the rule judge whole, a narrowing clause past a display's cut included;
//! one too long to hand it whole is judged by none, and the findings in its scope stay in the
//! verdict, named with the rule (realm @nick/craft, node #987).

use serde_json::{Value, json};

use super::{Pairs, RuleScope, apply};
use crate::memory::judge::{TITLE_MAX, judgeable};
use crate::memory::{PriorDecision, RecordKind};

const CLAUSE: &str = "but only in test code";

fn finding() -> Value {
    json!({"severity": "Medium", "title": "clone in a hot loop", "file": "src/a.rs", "line": 25, "tier": "confirmed", "why": "w"})
}

/// A rule over `.` whose title runs past `len` chars, then ends on `CLAUSE`.
fn rule(id: &str, len: usize) -> PriorDecision {
    PriorDecision {
        id: id.into(),
        kind: RecordKind::Rule,
        title: format!(
            "{}{CLAUSE}",
            "clones are fine in this crate ".repeat(len / 30 + 1)
        ),
        scope: ".".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    }
}

#[test]
fn a_rule_title_past_two_hundred_chars_reaches_the_rule_judge_whole() {
    let fs = [finding()];
    let p = Pairs::new(&fs, &[rule("rule-a", 300)], &[], RuleScope::All);
    let asks = p.asks(&fs).unwrap();
    assert_eq!(asks.len(), 1);
    assert!(
        asks[0].prompt.contains(CLAUSE),
        "the narrowing clause is judged"
    );
}

#[test]
fn a_rule_title_over_the_judges_bound_is_judged_by_none_and_its_finding_stays_named() {
    let fs = [finding()];
    let p = Pairs::new(&fs, &[rule("rule-long", TITLE_MAX)], &[], RuleScope::All);
    assert_eq!(p.sent(), 0);
    assert!(p.asks(&fs).unwrap().is_empty(), "no judge is handed it");
    let out = apply(fs.to_vec(), &p, &[], "why");
    assert!(out.covered.is_empty());
    assert_eq!(out.kept.len(), 1, "the finding stays in the verdict");
    let notice = out
        .notices
        .iter()
        .find(|n| n.contains("the title of rule rule-long is over 1200 chars"))
        .unwrap();
    assert!(notice.contains("so they stay in the verdict: "), "{notice}");
}

#[test]
fn beside_a_rule_too_long_to_judge_a_short_one_is_still_judged() {
    let fs = [finding()];
    let p = Pairs::new(
        &fs,
        &[rule("rule-long", TITLE_MAX), rule("rule-a", 30)],
        &[],
        RuleScope::All,
    );
    assert_eq!(
        p.pairs(),
        [(0, 1), (0, 0)],
        "the long rule's pair goes last"
    );
    assert_eq!(p.sent(), 1);
    // A verdict on the long rule's pair, which no judge was handed, is out of range and ignored.
    let covered = json!({"verdicts": [
        {"pair": 0, "covered": true, "violates": false, "why": "under it"},
        {"pair": 1, "covered": true, "violates": false, "why": "under it"},
    ]});
    let out = apply(fs.to_vec(), &p, &[Some(covered)], "why");
    assert_eq!(out.covered.len(), 1, "{:?}", out.notices);
    assert_eq!(out.covered[0]["priorDecision"], "rule-a");
}

/// Each rule too long to judge is named with the findings in its scope, though another rule's
/// judge died over the same finding and two long rules share it.
#[test]
fn every_rule_too_long_to_judge_is_named_whatever_else_left_its_finding_unjudged() {
    let fs = [finding()];
    let rules = [
        rule("rule-a", 30),
        rule("rule-long-1", TITLE_MAX),
        rule("rule-long-2", TITLE_MAX),
    ];
    let p = Pairs::new(&fs, &rules, &[], RuleScope::All);
    assert_eq!(p.sent(), 1);
    let out = apply(fs.to_vec(), &p, &[None], "why");
    assert_eq!(out.kept.len(), 1);
    for id in ["rule-long-1", "rule-long-2"] {
        let named = format!("the title of rule {id} is over 1200 chars");
        assert!(
            out.notices.iter().any(|n| n.contains(&named)),
            "{id}: {:?}",
            out.notices
        );
    }
    assert!(
        out.notices
            .iter()
            .any(|n| n.contains("the rule judge died or answered unreadably")),
        "{:?}",
        out.notices
    );
}

#[test]
fn a_title_of_exactly_the_judges_bound_is_judged_and_one_char_more_is_not() {
    let titled = |n: usize| PriorDecision {
        title: "a".repeat(n),
        ..rule("rule-a", 0)
    };
    assert!(judgeable(&titled(TITLE_MAX)), "1200 chars");
    assert!(!judgeable(&titled(TITLE_MAX + 1)), "1201 chars");
    // Its whitespace collapsed as the prompt collapses it: 1200 chars once two spaces are one.
    let spaced = PriorDecision {
        title: format!("{}  {}", "a".repeat(600), "a".repeat(599)),
        ..rule("rule-a", 0)
    };
    assert!(judgeable(&spaced));
}
