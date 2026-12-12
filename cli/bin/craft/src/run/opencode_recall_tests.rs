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

/// A repository whose AGENTS.md pins `value`.
fn pinned_repo(value: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("AGENTS.md"),
        format!("craft-memory: {value}\n"),
    )
    .unwrap();
    dir
}

fn opencode(agents: &[&str]) -> crate::run::host::Host {
    crate::run::host::Host {
        kind: crate::run::HostKind::OpenCode,
        models: std::iter::empty().collect(),
        thinking: crate::run::models::thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("opencode"),
        agents: Some(listed(agents)),
        delegate: None,
    }
}

fn listed(agents: &[&str]) -> Vec<String> {
    agents.iter().map(|a| (*a).to_owned()).collect()
}

#[test]
fn the_recall_runs_on_memory_recall_when_listed_or_the_list_is_unknown() {
    for agents in [Some(listed(&["review-task", "memory-recall"])), None] {
        let place = placement(&recall(), agents.as_deref(), true);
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
    let host = opencode(&["review-task", "memory-recall"]);
    let (root, repo) = (
        tempfile::tempdir().unwrap(),
        pinned_repo("mcp iskron @nick/craft"),
    );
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

/// Wherever the binary found craft — Claude Code's plugin cache, which `memory-recall` may not
/// read — the recall's message names no file under that root and sends it to no skill: the memory
/// skill's recall for an MCP store travels in the task itself (realm @nick/craft, node #951).
#[test]
fn the_recall_on_memory_recall_names_no_skill_file_under_the_craft_root() {
    let dir = tempfile::tempdir().unwrap();
    let mut task = recall();
    task.prompt_file = dir.path().join("memory-recall.md");
    task.schema_file = dir.path().join("memory-recall.schema.json");
    std::fs::write(
        &task.prompt_file,
        "1. Invoke the memory skill.\n2. Else do it yourself.",
    )
    .unwrap();
    std::fs::write(&task.schema_file, "{}").unwrap();
    let cache = tempfile::tempdir().unwrap();
    let root = cache
        .path()
        .join(".claude/plugins/cache/craft/craft/0.66.0");
    let repo = pinned_repo("mcp iskron @nick/craft");
    let r = opencode(&["review-task", "memory-recall"])
        .request(&task, "", (&root, repo.path()))
        .unwrap();
    assert_eq!(r.agent.as_deref(), Some("memory-recall"));
    assert!(
        !r.prompt.contains(&cache.path().display().to_string()),
        "{}",
        r.prompt
    );
    assert!(!r.prompt.contains("SKILL.md"), "{}", r.prompt);
    assert!(
        r.prompt.contains("load and read none of craft's skills")
            && r.prompt.contains("Make step 1's calls without it")
            && r.prompt
                .contains("the superseded or withdrawn records, never lessons")
            && r.prompt.contains("`craft_date`"),
        "{}",
        r.prompt
    );
    // Another task on an agent of craft's own still names where craft's skills are.
    let mut lens = task;
    lens.kind = Some("lens".into());
    lens.agent_type = Some("rust-reviewer".into());
    let r = opencode(&["review-task", "memory-recall", "rust-reviewer"])
        .request(&lens, "", (&root, repo.path()))
        .unwrap();
    assert_eq!(r.agent.as_deref(), Some("rust-reviewer"));
    assert!(r.prompt.contains("SKILL.md"), "{}", r.prompt);
}

#[test]
fn the_recall_falls_back_to_review_task_said_degraded_when_memory_recall_is_not_listed() {
    let place = placement(
        &recall(),
        Some(&listed(&["review-task", "rust-reviewer"])),
        true,
    );
    assert_eq!(
        (place.agent.as_str(), place.own, place.degraded.as_deref()),
        ("review-task", false, Some("memory-recall"))
    );
}

#[test]
fn only_the_recall_runs_on_memory_recall() {
    let mut lens = recall();
    lens.kind = Some("lens".into());
    let place = placement(
        &lens,
        Some(&listed(&["review-task", "memory-recall"])),
        false,
    );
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

/// Only the recall of a repository pinning an MCP store runs on `memory-recall`; one pinning the
/// harness, the repository's files or nothing runs on `review-task` as before, reading its prompt
/// file with no degraded note (realm @nick/craft, node #923).
#[test]
fn only_a_pinned_mcp_store_puts_the_recall_on_memory_recall() {
    let mcp = pinned_repo("mcp iskron @nick/craft");
    assert!(mcp_recall(&recall(), mcp.path()));
    let mut lens = recall();
    lens.kind = Some("lens".into());
    assert!(!mcp_recall(&lens, mcp.path()));
    for value in ["harness", "repo", "none"] {
        assert!(!mcp_recall(&recall(), pinned_repo(value).path()), "{value}");
    }
    assert!(!mcp_recall(&recall(), tempfile::tempdir().unwrap().path()));
}

#[test]
fn a_harness_recall_runs_on_review_task_reading_its_prompt_file_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let mut task = recall();
    task.prompt_file = dir.path().join("memory-recall.md");
    task.schema_file = dir.path().join("memory-recall.schema.json");
    std::fs::write(&task.prompt_file, "RECALL-PROMPT-7c1e").unwrap();
    std::fs::write(&task.schema_file, "{}").unwrap();
    let (root, repo) = (tempfile::tempdir().unwrap(), pinned_repo("harness"));
    let host = opencode(&["review-task", "memory-recall"]);
    let r = host.request(&task, "", (root.path(), repo.path())).unwrap();
    assert_eq!(r.agent.as_deref(), Some("review-task"));
    assert!(
        r.prompt.contains(&task.prompt_file.display().to_string()),
        "{}",
        r.prompt
    );
    let place = placement(
        &task,
        host.agents.as_deref(),
        mcp_recall(&task, repo.path()),
    );
    assert_eq!(place.degraded, None);
}
