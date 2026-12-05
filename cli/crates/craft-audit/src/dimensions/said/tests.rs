use craft_step::{Model, TaskState};
use serde_json::json;

use super::{Status, said};
use crate::dimensions::{Dimensions, Unneeded};
use crate::kind::AuditKind;
use crate::state::Task;

fn state(dims: Option<Dimensions>) -> crate::state::AuditState {
    let mut s = crate::report::tests::state(&["tool.py"]);
    s.dimensions = dims;
    s
}

fn selected(names: &[&str]) -> Dimensions {
    Dimensions {
        selected: names.iter().map(|n| (*n).to_owned()).collect(),
        ..Dimensions::default()
    }
}

fn task(name: &str, state: TaskState) -> Task {
    let mut t = Task::new(
        format!("dimension-1-{name}"),
        "d".into(),
        "p".into(),
        Model::Opus,
        json!({}),
        AuditKind::Dimension { name: name.into() },
    );
    t.state = state;
    t
}

fn status(s: &crate::state::AuditState) -> Vec<Status> {
    said(s).into_iter().map(|d| d.status).collect()
}

fn not_run(why: &str, open: bool) -> Status {
    Status::NotRun {
        why: why.into(),
        open,
    }
}

#[test]
fn a_run_written_before_the_dimensions_names_none() {
    assert!(said(&state(None)).is_empty());
}

#[test]
fn a_dimension_ran_only_through_an_answer_naming_its_evidence() {
    let mut s = state(Some(selected(&["architecture", "dead-code"])));
    let mut ran = task("architecture", TaskState::Answered);
    ran.answer = Some(json!({"findings": [{}, {}], "evidence": "Evidence: x"}));
    let mut bare = task("dead-code", TaskState::Answered);
    bare.answer = Some(json!({"findings": [], "evidence": " "}));
    s.tasks = vec![ran, bare];
    assert_eq!(
        status(&s),
        [
            Status::Ran { findings: 2 },
            not_run("its answer names no evidence of what it read and ran", true)
        ]
    );
}

#[test]
fn failures_are_named_but_an_unavailable_tool_is_not_repeated() {
    let names = [
        "architecture",
        "dead-code",
        "duplication",
        "test-health",
        "rust-deps",
    ];
    let mut s = state(Some(selected(&names)));
    let mut blocked = task("architecture", TaskState::Failed);
    blocked.error = Some("could not review: cargo-audit not installed".into());
    let mut died = task("dead-code", TaskState::Failed);
    died.error = Some("no answer file".into());
    let mut abandoned = task("duplication", TaskState::Failed);
    abandoned.abandoned = true;
    let pending = task("test-health", TaskState::Pending);
    s.tasks = vec![blocked, died, abandoned, pending];
    let got = said(&s);
    assert!(!got[0].open());
    assert!(got.iter().all(super::Said::holds_warning));
    assert!(got[1..].iter().all(super::Said::open));
    assert_eq!(
        got.iter().map(super::Said::line).collect::<Vec<_>>(),
        [
            "architecture: NOT RUN (it said it could not run: cargo-audit not installed)",
            "dead-code: NOT RUN (its agent gave no answer — no answer file)",
            "duplication: NOT RUN (its agent was abandoned at its deadline)",
            "test-health: NOT RUN (its agent has not answered yet)",
            "rust-deps: NOT RUN (no agent was handed it)",
        ]
    );
    let mut silent = task("rust-deps", TaskState::Failed);
    silent.error = None;
    s.tasks.push(silent);
    assert_eq!(
        said(&s)[4].line(),
        "rust-deps: NOT RUN (its agent gave no answer)"
    );
}

#[test]
fn a_dimension_turned_off_or_kept_by_a_red_gate_is_not_run_and_holds_nothing() {
    let mut off = selected(&["architecture"]);
    off.skipped = true;
    let s = state(Some(off));
    assert_eq!(
        status(&s),
        [not_run("skipped on request (`--no-dimensions`)", false)]
    );
    assert!(said(&s).iter().all(|d| !d.open() && d.not_run()));
    let mut red = state(Some(selected(&["architecture"])));
    red.gate = craft_review::gate::Gate {
        tracks: vec![craft_review::gate::Track {
            profile: "rust".into(),
            status: craft_review::gate::Status::Fail,
            ..craft_review::gate::Track::default()
        }],
        ..craft_review::gate::Gate::default()
    };
    assert_eq!(status(&red), [not_run("gate red", false)]);
}

#[test]
fn a_dimension_the_project_does_not_need_is_named_after_those_handed_out() {
    let mut d = selected(&["architecture"]);
    d.unneeded = vec![Unneeded {
        name: "rust-miri".into(),
        why: "not needed: no unsafe".into(),
    }];
    let got = said(&state(Some(d)));
    assert_eq!(got[1].line(), "rust-miri: not needed: no unsafe");
    assert!(!got[1].open() && !got[1].not_run());
}

/// Why a dimension did not run, or was not needed, reaches the report as one plain line: an
/// agent's words there pass no escape on (realm @nick/craft, node #858).
#[test]
fn why_a_dimension_did_not_run_is_said_plain() {
    let esc = |t: &str| format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}");
    let line = |status| {
        super::Said {
            name: "dead-code".into(),
            status,
        }
        .line()
    };
    assert_eq!(
        line(Status::Unavailable {
            why: esc("no knip\nhere")
        }),
        "dead-code: NOT RUN (no knip here)"
    );
    assert_eq!(
        line(Status::NotRun {
            why: esc("stopped"),
            open: true
        }),
        "dead-code: NOT RUN (stopped)"
    );
    assert_eq!(
        line(Status::NotNeeded { why: esc("no JS") }),
        "dead-code: no JS"
    );
}
