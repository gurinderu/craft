//! A decision's title reaches the match judge whole, a narrowing clause past a display's cut
//! included; one too long to hand it whole is judged by none, and its finding stays raised and
//! named (realm @nick/craft, node #987).

use serde_json::{Value, json};

use super::super::super::judge::{self, TITLE_MAX};
use super::super::super::matching::{Match, Plan};
use super::super::super::{PriorDecision, RecordKind};
use super::{Asked, matched};

const CLAUSE: &str = "but only where the caller already holds the lock";

fn finding() -> Value {
    json!({"severity": "Medium", "title": "nothing guards deletion of a referenced group", "file": "src/g.rs", "line": 100, "tier": "confirmed", "why": "w"})
}

/// A decision on `src/g.rs` whose title is the finding's, padded to past `len` chars, then `CLAUSE`.
fn record(len: usize) -> PriorDecision {
    let head = "nothing guards deletion of a referenced group ";
    let pad = "in the group store ".repeat(len / 19 + 1);
    PriorDecision {
        id: "decision-g".into(),
        kind: RecordKind::Decision,
        title: format!("{head}{pad}{CLAUSE}"),
        scope: "src/g.rs".into(),
        reason: "r".into(),
        ..PriorDecision::default()
    }
}

fn disputed() -> [Plan; 1] {
    [Plan {
        sure: None,
        disputed: vec![0],
    }]
}

#[test]
fn a_title_past_two_hundred_chars_reaches_the_match_judge_whole() {
    let (f, d) = ([finding()], [record(300)]);
    assert!(crate::js::len(&d[0].title) > 300);
    let a = Asked::new(&f, &d, &disputed(), &|_, _| false, &[]);
    assert_eq!(a.pairs, [(0, 0)]);
    let prompt = judge::match_pairs_json(&[(&d[0], &f[0])]);
    assert!(prompt.contains(CLAUSE), "{prompt}");
}

#[test]
fn a_title_over_the_judges_bound_is_judged_by_none_and_its_finding_stays_raised_and_named() {
    let (f, d) = ([finding()], [record(TITLE_MAX)]);
    assert!(crate::js::len(&d[0].title) > TITLE_MAX);
    let a = Asked::new(&f, &d, &disputed(), &|_, _| false, &[]);
    assert!(a.pairs.is_empty(), "{:?}", a.pairs);
    let m = matched(&f, &d, &disputed(), &a, None);
    assert_eq!(m.matches, [None], "the shared title sets nothing aside");
    let line = m
        .refused
        .iter()
        .find(|r| r.contains("whose record's title is over 1200 chars were not judged"))
        .unwrap();
    assert!(line.starts_with("1 disputed"), "{line}");
    assert!(
        line.ends_with("the 1 record(s) not judged against them: decision-g"),
        "{line}"
    );
    assert!(
        !m.refused
            .iter()
            .any(|r| r.contains("past the judge's bound")),
        "{:?}",
        m.refused
    );
}

#[test]
fn a_re_raised_match_of_a_title_over_the_bound_is_not_asked_and_says_so() {
    let (f, d) = ([finding()], [record(TITLE_MAX)]);
    let plans = [Plan {
        sure: Some(Match {
            at: 0,
            how: "matched by file:line+lens".into(),
        }),
        disputed: Vec::new(),
    }];
    let a = Asked::new(&f, &d, &plans, &|_, _| true, &[]);
    assert!(a.pairs.is_empty(), "{:?}", a.pairs);
    let m = matched(&f, &d, &plans, &a, None);
    assert!(
        m.notes.iter().any(|n| n
            .starts_with("1 re-raised matched pair(s) whose record's title is over 1200 chars")),
        "{:?}",
        m.notes
    );
}
