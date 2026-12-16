//! Past the match judge's bound, a High a human's decision answers is among the pairs a record can
//! set aside, by the same test as `pair_rank` (realm @nick/craft, nodes #196, #602): it is judged
//! before the Medium pairs, not cut and raised by the title rule.

use serde_json::{Value, json};

use super::super::super::matching::Plan;
use super::super::super::{PriorDecision, RecordKind};
use super::{Asked, PAIRS_MAX};

fn finding(i: usize, file: &str, severity: &str) -> Value {
    json!({"severity": severity, "title": format!("finding {i} nothing guards removal"), "file": file, "line": 100 + i, "tier": "confirmed", "why": "w"})
}

fn record(id: &str, scope: &str, decided_by: &str) -> PriorDecision {
    PriorDecision {
        id: id.into(),
        kind: RecordKind::Decision,
        title: "nothing guards deletion of a referenced group".into(),
        scope: scope.into(),
        reason: "r".into(),
        decided_by: decided_by.into(),
        ..PriorDecision::default()
    }
}

/// The pairs asked of `PAIRS_MAX + 2` Medium findings, each disputed with record 0, and one High,
/// disputed with record 1 decided by `decided_by`; the High is the last finding.
fn asked(decided_by: &str) -> (Vec<(usize, usize)>, usize) {
    let mut findings: Vec<Value> = (0..PAIRS_MAX + 2)
        .map(|i| finding(i, "src/g.rs", "Medium"))
        .collect();
    findings.push(finding(0, "src/h.rs", "High"));
    let ds = [
        record("decision-g", "src/g.rs", "agent"),
        record("decision-h", "src/h.rs", decided_by),
    ];
    let plans: Vec<Plan> = (0..findings.len())
        .map(|fi| Plan {
            sure: None,
            disputed: vec![usize::from(fi == PAIRS_MAX + 2)],
        })
        .collect();
    let a = Asked::new(&findings, &ds, &plans, &|_, _| false, &[]);
    (a.pairs, PAIRS_MAX + 2)
}

#[test]
fn past_the_bound_a_high_a_human_decided_is_judged_ahead_of_the_medium_pairs() {
    let (pairs, high) = asked("human");
    assert_eq!(pairs.len(), PAIRS_MAX);
    assert!(pairs.contains(&(high, 1)), "{pairs:?}");
}

#[test]
fn past_the_bound_a_high_no_human_decided_goes_after_the_pairs_a_record_can_set_aside() {
    let (pairs, high) = asked("agent");
    assert_eq!(pairs.len(), PAIRS_MAX);
    assert!(!pairs.contains(&(high, 1)), "{pairs:?}");
}

/// The refusal naming the pairs past the bound when `focus` names the reviewed paths, or none.
fn cut_refusal(focus: &[String]) -> String {
    let findings: Vec<Value> = (0..=PAIRS_MAX)
        .map(|i| finding(i, "src/g.rs", "Medium"))
        .collect();
    let ds = [record("decision-g", "src/g.rs", "agent")];
    let plans: Vec<Plan> = (0..findings.len())
        .map(|_| Plan {
            sure: None,
            disputed: vec![0],
        })
        .collect();
    let a = Asked::new(&findings, &ds, &plans, &|_, _| false, focus);
    let m = super::matched(&findings, &ds, &plans, &a, None);
    m.refused
        .into_iter()
        .find(|r| r.contains("past the judge's bound"))
        .unwrap()
}

#[test]
fn past_the_bound_a_run_given_no_reviewed_paths_says_so_and_one_given_them_names_them() {
    let pathless = cut_refusal(&[]);
    assert!(
        pathless.contains("not judged — no reviewed paths are given here, so judged first were the pairs whose record"),
        "{pathless}"
    );
    let paths = cut_refusal(&["src/g.rs".to_owned()]);
    assert!(
        paths.contains("not judged — judged first were the findings on the reviewed paths and the priors re-adjudicated"),
        "{paths}"
    );
}

/// `PAIRS_MAX + 1` Medium findings whose titles are the record's own, each disputed with it, and
/// what the matching made of them with no answer from the judge.
fn past_the_bound() -> (Asked, super::Matched) {
    let title = "nothing guards deletion of a referenced group";
    let findings: Vec<Value> = (0..=PAIRS_MAX)
        .map(|i| json!({"severity": "Medium", "title": title, "file": "src/g.rs", "line": 100 + i, "tier": "confirmed", "why": "w"}))
        .collect();
    let ds = [record("decision-g", "src/g.rs", "agent")];
    let plans: Vec<Plan> = (0..findings.len())
        .map(|_| Plan {
            sure: None,
            disputed: vec![0],
        })
        .collect();
    let a = Asked::new(&findings, &ds, &plans, &|_, _| false, &[]);
    let m = super::matched(&findings, &ds, &plans, &a, None);
    (a, m)
}

#[test]
fn past_the_bound_a_pair_sets_nothing_aside_while_an_asked_one_unanswered_falls_back_to_its_title()
{
    let (a, m) = past_the_bound();
    let (cut, _) = a.ranked[PAIRS_MAX];
    assert_eq!(
        m.matches[cut], None,
        "the finding past the bound stays raised"
    );
    for &(fi, _) in &a.pairs {
        let how = m.matches[fi].as_ref().map(|x| x.how.as_str());
        assert!(
            how.is_some_and(|h| h.starts_with("matched by title")),
            "finding {fi}: {how:?}"
        );
    }
}

#[test]
fn past_the_bound_the_line_counts_the_pairs_findings_and_records_and_names_them() {
    let (a, m) = past_the_bound();
    let (cut, _) = a.ranked[PAIRS_MAX];
    let line = m
        .refused
        .iter()
        .find(|r| r.contains("past the judge's bound"))
        .unwrap();
    assert!(
        line.starts_with(
            "1 disputed record–finding pair(s) past the judge's bound of 40 were not judged — "
        ),
        "{line}"
    );
    assert!(line.contains("so these findings stay raised"), "{line}");
    assert!(
        line.contains(&format!("@ src/g.rs:{} ~ decision-g", 100 + cut)),
        "{line}"
    );
    assert!(
        line.ends_with("; over 1 finding(s), the 1 record(s) not judged against them: decision-g"),
        "{line}"
    );
}

/// A deadnix finding, naming no rule, whose candidate record the judge gave no verdict on and whose
/// title no tool record shares, is raised and named once, though it is asked about with two.
#[test]
fn an_asked_tool_finding_naming_no_rule_left_unjudged_is_raised_and_named_once() {
    let findings = [
        json!({"severity": "Low", "title": "unused binding x", "file": "src/g.nix", "line": 12, "lens": "deadnix", "tier": "confirmed", "why": "w"}),
    ];
    let mut ds = [
        record("decision-a", "src/g.nix", "agent"),
        record("decision-b", "src/g.nix", "agent"),
    ];
    for d in &mut ds {
        d.line = 10;
        d.lens = "deadnix".into();
    }
    let plans = [Plan {
        sure: None,
        disputed: vec![0, 1],
    }];
    let a = Asked::new(&findings, &ds, &plans, &|_, _| false, &[]);
    let m = super::matched(&findings, &ds, &plans, &a, None);
    assert_eq!(m.matches, [None]);
    let named: Vec<&String> = m
        .refused
        .iter()
        .filter(|r| r.starts_with("1 tool finding(s) naming no rule had a candidate record the judge gave no verdict on"))
        .collect();
    assert_eq!(named.len(), 1, "{:?}", m.refused);
    assert!(named[0].ends_with("src/g.nix:12"), "{}", named[0]);
}
