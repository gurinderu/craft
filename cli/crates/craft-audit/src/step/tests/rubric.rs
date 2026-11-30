//! Installed-only criteria through dispatch, answer acceptance, report and record.

use serde_json::json;

use super::{Fake, answer, args, clean, finding, found, ids, next, open, scratch};
use crate::step::{Said, report_path};

mod partial;

#[test]
fn no_installation_cannot_turn_a_clean_answer_into_approve() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let mut a = args(None);
    a.craft_root = None;
    let step = open(&s, a, &w);
    let state = crate::state::load(&s.run).unwrap();
    let ctx = crate::prompts::context(&state);
    for task in &state.tasks {
        let prompt = crate::prompts::written(&ctx, task).unwrap();
        assert!(!prompt.contains("CLAUDE_PLUGIN_ROOT"), "{prompt}");
        assert!(
            prompt.contains("only from the craft installation"),
            "{prompt}"
        );
    }
    clean(&s.run, &step);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "INCOMPLETE", "{done}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(report.contains("INCOMPLETE"), "{report}");
    let record = &w.calls.borrow()[0]["record"];
    assert!(
        record["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{record}"
    );
}

#[test]
fn a_project_copy_does_not_attest_to_the_installed_rules() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    let tasks = ids(&step);
    for id in &tasks {
        let mut a = found(&[]);
        a["rubricRead"] = json!([s.repo.join("skills/review-rules/SKILL.md")]);
        answer(&s.run, id, &a);
    }
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "INCOMPLETE", "{done}");
    let state = crate::state::load(&s.run).unwrap();
    assert!(state.tasks.iter().all(|t| {
        t.error
            .as_ref()
            .unwrap()
            .contains("installed rubric not read")
    }));
}

#[test]
fn a_legacy_pending_task_cannot_bypass_installed_rubrics() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    let mut state = crate::state::load(&s.run).unwrap();
    for task in &mut state.tasks {
        task.marks = crate::prompts::rubric::Rubric::default();
    }
    crate::state::save(&s.run, &state).unwrap();
    for id in ids(&step) {
        let mut a = found(&[]);
        a["rubricRead"] = json!([]);
        answer(&s.run, &id, &a);
    }
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "INCOMPLETE", "{done}");
    let state = crate::state::load(&s.run).unwrap();
    assert!(state.tasks.iter().all(|t| !t.marks.rubric_files.is_empty()));
    assert_eq!(w.calls.borrow()[0]["record"]["verdict"], "INCOMPLETE");
}

#[test]
fn submitting_an_answer_does_not_rebind_already_dispatched_criteria() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    clean(&s.run, &step);
    let mut state = crate::state::load(&s.run).unwrap();
    // The installation can disappear after dispatch, when its files were read.
    state.args.craft_root = None;
    crate::state::save(&s.run, &state).unwrap();
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Approve", "{done}");
    assert_eq!(w.calls.borrow()[0]["record"]["verdict"], "Approve");
}

#[test]
fn unread_dimension_criteria_hold_the_report_and_record_incomplete() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = crate::step::start(
        &crate::step::StartOptions {
            cwd: s.repo.clone(),
            run_dir: s.run.clone(),
            args: args(None),
            gate: None,
            dimensions: Some(crate::dimensions::DimensionSetup::default()),
        },
        &w,
    )
    .unwrap();
    for id in ids(&step) {
        let mut a = found(&[]);
        if id.starts_with("dimension-") {
            a["evidence"] = json!("Evidence: inspected the project");
        }
        answer(&s.run, &id, &a);
    }
    let state = crate::state::load(&s.run).unwrap();
    let task = state
        .tasks
        .iter()
        .find(|t| matches!(t.kind, crate::kind::AuditKind::Dimension { .. }))
        .unwrap();
    let mut a = found(&[]);
    a["evidence"] = json!("Evidence: inspected the project");
    a["rubricRead"] = json!([]);
    a["blocked"] = json!({"couldNotLook": true, "what": "no tool or rubric"});
    answer(&s.run, &task.id, &a);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Warning (INCOMPLETE)", "{done}");
    assert_eq!(w.calls.borrow()[0]["record"]["verdict"], done["verdict"]);
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(report.contains("installed rubric not read"), "{report}");
}

#[test]
fn an_unread_rubric_never_lowers_an_independently_verified_block() {
    for verifier_read in [true, false] {
        let s = scratch(&["tool.py"]);
        let w = Fake::default();
        let step = open(&s, args(None), &w);
        let tasks = ids(&step);
        answer(&s.run, &tasks[0], &found(&[finding("High", "tool.py")]));
        let mut unread = found(&[]);
        unread["rubricRead"] = json!([]);
        answer(&s.run, &tasks[1], &unread);
        for id in &tasks[2..] {
            answer(&s.run, id, &found(&[]));
        }
        let verify = next(&s.run, &w, &Said::default());
        let mut vote = json!({"verdicts": [{"index": 0, "refuted": false,
            "citedLineMatches": true, "reachable": true, "premiseSupported": true,
            "behaviourIntended": false, "harmSupported": true,
            "confirmedHarmLevel": "outage", "reason": "observed"}]});
        if !verifier_read {
            vote["rubricRead"] = json!([]);
        }
        answer(&s.run, &ids(&verify)[0], &vote);
        let done = next(&s.run, &w, &Said::default());
        let expected = if verifier_read {
            "Block (INCOMPLETE)"
        } else {
            "INCOMPLETE"
        };
        assert_eq!(done["verdict"], expected, "{done}");
        assert_eq!(w.calls.borrow()[0]["record"]["verdict"], expected);
        let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
        assert!(
            report.contains(&format!("## Verdict\n\n**{expected}**")),
            "{report}"
        );
    }
}
