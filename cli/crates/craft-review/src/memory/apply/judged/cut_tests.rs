//! What becomes of the pairs past the match judge's bound (realm @nick/craft, node #987): they
//! set nothing aside, not even by their titles, while a finding's asked pairs still match, and the
//! report names them once.

use serde_json::{Value, json};

use super::super::super::matching::Plan;
use super::super::super::{PriorDecision, RecordKind};
use super::{Asked, Matched, PAIRS_MAX, matched};

fn record(id: &str, scope: &str, title: &str) -> PriorDecision {
    PriorDecision {
        id: id.into(),
        kind: RecordKind::Decision,
        title: title.into(),
        scope: scope.into(),
        reason: "r".into(),
        decided_by: "agent".into(),
        ..PriorDecision::default()
    }
}

const TITLE: &str = "nothing guards deletion of a referenced group";

/// `PAIRS_MAX + 1` Medium findings whose titles are the record's own, each disputed with it, and
/// what the matching made of them with no answer from the judge.
fn past_the_bound() -> (Asked, Matched) {
    let findings: Vec<Value> = (0..=PAIRS_MAX)
        .map(|i| json!({"severity": "Medium", "title": TITLE, "file": "src/g.rs", "line": 100 + i, "tier": "confirmed", "why": "w"}))
        .collect();
    let ds = [record("decision-g", "src/g.rs", TITLE)];
    let plans: Vec<Plan> = (0..findings.len())
        .map(|_| Plan {
            sure: None,
            disputed: vec![0],
        })
        .collect();
    let a = Asked::new(&findings, &ds, &plans, &|_, _| false, &[]);
    let m = matched(&findings, &ds, &plans, &a, None);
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
        record("decision-a", "src/g.nix", TITLE),
        record("decision-b", "src/g.nix", TITLE),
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
    let m = matched(&findings, &ds, &plans, &a, None);
    assert_eq!(m.matches, [None]);
    let named: Vec<&String> = m
        .refused
        .iter()
        .filter(|r| r.starts_with("1 tool finding(s) naming no rule had a candidate record the judge gave no verdict on"))
        .collect();
    assert_eq!(named.len(), 1, "{:?}", m.refused);
    assert!(named[0].ends_with("src/g.nix:12"), "{}", named[0]);
}

/// What the matching makes of findings whose pairs were asked as `pairs` and cut as `cut`, the
/// judge giving no answer.
fn split(
    findings: &[Value],
    ds: &[PriorDecision],
    pairs: &[(usize, usize)],
    cut: &[(usize, usize)],
) -> Matched {
    let plans: Vec<Plan> = (0..findings.len())
        .map(|fi| Plan {
            sure: None,
            disputed: pairs
                .iter()
                .chain(cut)
                .filter(|p| p.0 == fi)
                .map(|p| p.1)
                .collect(),
        })
        .collect();
    let a = Asked {
        ranked: pairs.iter().chain(cut).copied().collect(),
        pairs: pairs.to_vec(),
        disputed: pairs.len(),
        notes: Vec::new(),
        pathless: true,
    };
    matched(findings, ds, &plans, &a, None)
}

#[test]
fn a_findings_asked_pair_still_matches_by_its_title_beside_one_past_the_bound() {
    let f = [
        json!({"severity": "Medium", "title": TITLE, "file": "src/g.rs", "line": 100, "tier": "confirmed", "why": "w"}),
    ];
    let ds = [
        record(
            "decision-other",
            "src/g.rs",
            "an unrelated claim about logging",
        ),
        record("decision-same", "src/g.rs", TITLE),
    ];
    let asked_same = split(&f, &ds, &[(0, 1)], &[(0, 0)]);
    let at = asked_same.matches[0].as_ref().map(|m| m.at);
    assert_eq!(at, Some(1), "the asked pair matches by its title");
    let cut_same = split(&f, &ds, &[(0, 0)], &[(0, 1)]);
    assert_eq!(
        cut_same.matches[0], None,
        "the cut pair's title sets nothing aside"
    );
}

#[test]
fn the_cut_line_counts_pairs_findings_and_records_apart() {
    let fs: Vec<Value> = (0..2)
        .map(|i| json!({"severity": "Medium", "title": format!("t{i}"), "file": "src/g.rs", "line": 100 + i, "tier": "confirmed", "why": "w"}))
        .collect();
    let ds = [
        record("decision-a", "src/g.rs", "a"),
        record("decision-b", "src/g.rs", "b"),
        record("decision-c", "src/g.rs", "c"),
    ];
    let line = super::cut_line(&fs, &ds, &[(0, 0), (0, 1), (0, 2), (1, 0)], (false, "how"));
    assert!(
        line.starts_with(
            "4 disputed record–finding pair(s) past the judge's bound of 40 were not judged — how; "
        ),
        "{line}"
    );
    assert!(
        line.ends_with("; over 2 finding(s), the 3 record(s) not judged against them: decision-a, decision-b, decision-c"),
        "{line}"
    );
}

#[test]
fn a_rule_less_tool_finding_the_cut_line_names_is_not_named_again_as_unjudged() {
    let tool = |line: u64| json!({"severity": "Low", "title": format!("unused binding at {line}"), "file": "src/g.nix", "line": line, "lens": "deadnix", "tier": "confirmed", "why": "w"});
    let fs = [tool(12), tool(40)];
    let ds = [
        record("decision-a", "src/g.nix", "a"),
        record("decision-b", "src/g.nix", "b"),
    ];
    // Finding 0 is asked with one record and cut with the other; finding 1 only cut.
    let m = split(&fs, &ds, &[(0, 0)], &[(0, 1), (1, 0)]);
    assert_eq!(m.matches, [None, None]);
    let cut = m
        .refused
        .iter()
        .find(|r| r.contains("past the judge's bound"))
        .unwrap();
    assert!(
        cut.contains("src/g.nix:12 ~ decision-b") && cut.contains("src/g.nix:40 ~ decision-a"),
        "{cut}"
    );
    assert!(
        !m.refused
            .iter()
            .any(|r| r.contains("tool finding(s) naming no rule")),
        "{:?}",
        m.refused
    );
}
