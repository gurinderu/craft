//! The note on a rubric's session sections rides only on a lens whose prompt names a skill.

use serde_json::json;

use crate::agent::Model;
use crate::state::{RunState, STATE_VERSION, Task, TaskKind};

fn lens(id: &str, prompt: &str) -> Task {
    Task::new(
        id.into(),
        id.into(),
        prompt.into(),
        Model::Opus,
        json!({}),
        TaskKind::Lens {
            profile: "general".into(),
            lens: "errors".into(),
            round: 1,
            slice: None,
            with: Vec::new(),
        },
    )
}

/// A lens naming a skill is given the skill block — here with no path known, as no plugin root is
/// set — and told what of its rubric is not its own; a lens naming none gets no skill block and so
/// no such note: there is no rubric to scope.
#[test]
fn only_a_lens_handed_a_skill_file_is_told_what_of_its_rubric_is_not_its_own() {
    let mut run: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [], "uncovered": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    run.tasks = vec![
        lens("named", "Load the rust-review skill for the rubric."),
        lens("bare", "Judge the error handling of the files below."),
    ];
    let d = tempfile::tempdir().unwrap();
    super::write_pending(d.path(), &run).unwrap();
    let prompt = |id: &str| {
        std::fs::read_to_string(super::tasks_dir(d.path()).join(format!("{id}.md"))).unwrap()
    };
    let named = prompt("named");
    assert!(
        named.contains("SKILL FILES:") && named.contains("RUBRIC SCOPE: "),
        "{named}"
    );
    let bare = prompt("bare");
    assert!(bare.starts_with("Judge the error handling"), "{bare}");
    assert!(
        !bare.contains("SKILL FILES:") && !bare.contains("RUBRIC SCOPE"),
        "{bare}"
    );
}
