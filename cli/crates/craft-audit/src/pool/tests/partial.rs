//! A dimension's later answer replaces its earlier one only when it ran: a partial one (its rubric
//! unread) leaves the earlier findings standing, and a finding it repeats is pooled once.

use craft_step::TaskState;
use serde_json::{Value, json};

use super::{task, verify, vote};
use crate::kind::AuditKind;
use crate::pool::{pool, settle, unjudged};
use crate::state::Task;

const RUBRIC: &str = "/craft/skills/refactoring/SKILL.md";

/// An answer of the architecture dimension with `findings`, its rubric read when `read`.
fn answer(findings: &[Value], read: bool) -> Task {
    let mut a = json!({"findings": findings, "evidence": "Evidence: x"});
    if read {
        a["rubricRead"] = json!([RUBRIC]);
    }
    let mut t = task(
        AuditKind::Dimension {
            name: "architecture".into(),
        },
        TaskState::Answered,
        Some(a),
    );
    t.marks.rubric_files = vec![RUBRIC.into()];
    t
}

fn high(title: &str) -> Value {
    json!({"file": "src/a.rs", "line": 3, "severity": "High", "title": title, "why": "w",
        "harmLevel": "outage"})
}

fn confirmed(findings: Vec<usize>) -> Task {
    task(
        verify(findings),
        TaskState::Answered,
        Some(json!({"verdicts": [vote(0, false)]})),
    )
}

fn stands(tasks: &[Task]) -> Vec<bool> {
    let scout = crate::report::tests::state(&["src/a.rs"]).scout;
    pool(&[], tasks, &scout)
        .iter()
        .map(|p| !p.superseded)
        .collect()
}

#[test]
fn a_partial_answer_with_no_findings_keeps_an_earlier_partial_answers_confirmed_high() {
    let tasks = [
        answer(&[high("h")], false),
        confirmed(vec![0]),
        answer(&[], false),
    ];
    assert_eq!(stands(&tasks), [true]);
    let scout = crate::report::tests::state(&["src/a.rs"]).scout;
    let settled = settle(&pool(&[], &tasks, &scout), &tasks);
    assert_eq!(settled.len(), 1, "{settled:?}");
    assert_eq!(
        crate::report::verdict(&settled, true, false),
        "Block (INCOMPLETE)"
    );
}

#[test]
fn a_partial_answer_repeating_an_earlier_partial_answers_finding_counts_it_once() {
    let tasks = [
        answer(&[high("h")], false),
        confirmed(vec![0]),
        answer(&[high("h"), high("other")], false),
    ];
    assert_eq!(stands(&tasks), [true, false, true]);
    let scout = crate::report::tests::state(&["src/a.rs"]).scout;
    let p = pool(&[], &tasks, &scout);
    assert_eq!(unjudged(&p, &tasks, &[]), [2]);
    assert_eq!(settle(&p, &tasks).len(), 2);
}

#[test]
fn a_later_answer_that_ran_replaces_an_earlier_partial_one() {
    let tasks = [
        answer(&[high("h")], false),
        confirmed(vec![0]),
        answer(&[high("h")], true),
    ];
    assert_eq!(stands(&tasks), [false, true]);
}

#[test]
fn a_partial_answer_after_one_that_ran_leaves_it_standing_its_repeats_pooled_once() {
    let tasks = [answer(&[high("h")], true), answer(&[high("h")], false)];
    assert_eq!(stands(&tasks), [true, false]);
}

#[test]
fn a_partial_answers_finding_stands_where_only_an_answer_replaced_since_held_it() {
    let tasks = [
        answer(&[high("h")], true),
        answer(&[], true),
        answer(&[high("h")], false),
    ];
    assert_eq!(stands(&tasks), [false, true]);
}

#[test]
fn a_lens_named_as_a_dimension_holds_no_copy_of_that_dimensions_finding() {
    let lens = task(
        AuditKind::Lens {
            profile: "rust".into(),
            lens: "architecture".into(),
            batch: 0,
        },
        TaskState::Answered,
        Some(json!({"findings": [high("h")]})),
    );
    assert_eq!(stands(&[lens, answer(&[high("h")], false)]), [true, true]);
}
