//! A finished step counts as unread what its report's Files line does — the files a resume reads
//! and those only a lens of a profile this craft no longer ships was to read — while `unread.txt`
//! lists only the first.

use serde_json::Value;

use super::super::*;
use crate::kind::AuditKind;
use crate::step::{record_path, unread_path};

/// The run's `rust` part and its lens tasks renamed `retired`, as a run started under a craft that
/// shipped it holds them: the ids of those tasks.
fn retire_rust(run: &std::path::Path) -> Vec<String> {
    let mut state = crate::state::load(run).unwrap();
    for part in state.scout.parts.iter_mut().filter(|p| p.profile == "rust") {
        "retired".clone_into(&mut part.profile);
    }
    let mut ids = Vec::new();
    for t in &mut state.tasks {
        if let AuditKind::Lens { profile, .. } = &mut t.kind
            && profile == "rust"
        {
            "retired".clone_into(profile);
            ids.push(t.id.clone());
        }
    }
    crate::state::save(run, &state).unwrap();
    ids
}

fn kind(state: &crate::state::AuditState, id: &str) -> AuditKind {
    state
        .tasks
        .iter()
        .find(|t| t.id == id)
        .unwrap()
        .kind
        .clone()
}

#[test]
fn the_step_and_record_count_unread_as_the_report_and_the_list_holds_what_a_resume_reads() {
    let s = scratch(&["a.rs", "tool.py"]);
    let w = Fake::default();
    let start = open(&s, args(None), &w);
    let gone = retire_rust(&s.run);
    assert!(!gone.is_empty(), "{start}");
    let state = crate::state::load(&s.run).unwrap();
    let general: Vec<String> = ids(&start)
        .into_iter()
        .filter(|id| matches!(kind(&state, id), AuditKind::Lens { profile, .. } if profile == "general"))
        .collect();
    let (cut, rest) = general.split_first().unwrap();
    for id in rest {
        answer(&s.run, id, &found(&[]));
    }
    let mut dead = gone;
    dead.push(cut.clone());
    let said = Said {
        abandoned: &dead,
        ..Said::default()
    };
    let done = next(&s.run, &w, &said);
    assert_eq!(done["done"], true, "{done}");
    let report = std::fs::read_to_string(crate::step::report_path(&s.run)).unwrap();
    assert!(report.contains("- Files: 0 of 2 read"), "{report}");
    assert_eq!(done["unread"]["count"], 2, "{done}");
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(record_path(&s.run)).unwrap()).unwrap();
    assert_eq!(record["audit"]["unread"], 2, "{record}");
    let list = std::fs::read_to_string(unread_path(&s.run)).unwrap();
    assert_eq!(list, "tool.py\n");
}
