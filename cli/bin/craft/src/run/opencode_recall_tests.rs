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
            ("memory-recall", false, None),
            "{agents:?}"
        );
    }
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
