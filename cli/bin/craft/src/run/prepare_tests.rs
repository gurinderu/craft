use std::path::PathBuf;

use serde_json::json;

use super::*;

#[test]
fn a_wire_task_is_read_and_a_round_with_nothing_weaker_notes_nothing() {
    let task = Task::of(&json!({
        "id": "t", "label": "t", "model": "opus",
        "promptFile": "/p", "schemaFile": "/s", "answerFile": "/a", "kind": "lens",
    }))
    .unwrap();
    assert_eq!(task.prompt_file, PathBuf::from("/p"));
    assert_eq!(task.kind.as_deref(), Some("lens"));
    assert!(Prepared::default().notes(1, "pi").is_empty());
}

#[test]
fn a_recall_that_ran_on_review_task_is_said_unable_to_reach_the_store() {
    let mut p = Prepared::default();
    p.moved.insert("memory-recall".into(), 1);
    p.moved.insert("rust-reviewer".into(), 2);
    let notes = p.notes(3, "OpenCode");
    assert_eq!(
        notes,
        [
            "round 3: the memory recall ran on `review-task`, which has none of the memory store's tools: this OpenCode does not list craft's `memory-recall` agent (add the craft package of this release, or rerun integrations/opencode/install.sh), so it cannot read an MCP memory store.",
            "round 3: 2 task(s) named `rust-reviewer`, an agent this OpenCode does not have or that may not read craft's skills under this run's plugin root, and ran on `review-task` with its prompt body.",
        ]
    );
}
