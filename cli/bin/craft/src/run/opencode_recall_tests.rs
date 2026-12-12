//! The memory recall's place on opencode: craft's `memory-recall` agent, the one with the store's
//! tools, when the host lists it; else `review-task`, said degraded.

use std::path::PathBuf;

use super::*;

fn recall() -> Task {
    Task {
        id: "memory-recall".into(),
        label: "memory-recall".into(),
        model: "sonnet".into(),
        prompt_file: PathBuf::from("/p"),
        schema_file: PathBuf::from("/s"),
        answer_file: PathBuf::from("/a"),
        agent_type: None,
        consumer_agent: None,
        kind: Some("recall".into()),
    }
}

fn listed(agents: &[&str]) -> Vec<String> {
    agents.iter().map(|a| (*a).to_owned()).collect()
}

#[test]
fn the_recall_runs_on_memory_recall_when_listed_or_the_list_is_unknown() {
    for agents in [Some(listed(&["review-task", "memory-recall"])), None] {
        let place = placement(&recall(), agents.as_deref());
        assert_eq!(
            (place.agent.as_str(), place.own, place.degraded),
            ("memory-recall", true, None),
            "{agents:?}"
        );
    }
}

/// The recall's agent reads nothing outside the repository: its request carries the prompt and
/// schema in the message, never as files under the run directory.
#[test]
fn the_recall_on_memory_recall_is_given_its_prompt_and_schema_in_the_message() {
    let dir = tempfile::tempdir().unwrap();
    let mut task = recall();
    task.prompt_file = dir.path().join("memory-recall.md");
    task.schema_file = dir.path().join("memory-recall.schema.json");
    std::fs::write(&task.prompt_file, "RECALL-PROMPT-7c1e").unwrap();
    std::fs::write(&task.schema_file, r#"{"title":"RECALL-SCHEMA-2b9d"}"#).unwrap();
    let host = crate::run::host::Host {
        kind: crate::run::HostKind::OpenCode,
        models: std::iter::empty().collect(),
        thinking: crate::run::models::thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("opencode"),
        agents: Some(listed(&["review-task", "memory-recall"])),
        delegate: None,
    };
    let (root, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let r = host.request(&task, "", (root.path(), repo.path())).unwrap();
    assert_eq!(r.agent.as_deref(), Some("memory-recall"));
    assert!(
        r.prompt.contains("RECALL-PROMPT-7c1e") && r.prompt.contains("RECALL-SCHEMA-2b9d"),
        "{}",
        r.prompt
    );
    assert!(
        !r.prompt.contains(&dir.path().display().to_string()),
        "{}",
        r.prompt
    );
}

#[test]
fn the_recall_falls_back_to_review_task_said_degraded_when_memory_recall_is_not_listed() {
    let place = placement(&recall(), Some(&listed(&["review-task", "rust-reviewer"])));
    assert_eq!(
        (place.agent.as_str(), place.own, place.degraded.as_deref()),
        ("review-task", false, Some("memory-recall"))
    );
}

#[test]
fn only_the_recall_runs_on_memory_recall() {
    let mut lens = recall();
    lens.kind = Some("lens".into());
    let place = placement(&lens, Some(&listed(&["review-task", "memory-recall"])));
    assert_eq!(
        (place.agent.as_str(), place.degraded),
        ("review-task", None)
    );
}

#[test]
fn the_recall_agent_is_known_listed_only_by_its_name() {
    assert!(recall_agent_listed(None));
    assert!(recall_agent_listed(Some(&listed(&["memory-recall"]))));
    assert!(!recall_agent_listed(Some(&listed(&[
        "review-task",
        "memory-recall-x"
    ]))));
}
