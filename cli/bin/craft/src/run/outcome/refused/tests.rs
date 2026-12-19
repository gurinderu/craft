//! The refusal tests, by what they judge, and what they share: a task laid out as the binary lays
//! it, a refused run, a reply.

use std::path::Path;

use craft_agent::opencode::stream::Denial;

use super::super::*;

/// A task of the run `<dir>/run`, laid out as the binary lays it — `tasks/t.md`, its schema
/// `schema` beside it, its answer under `answers/`.
pub(super) fn task_in(dir: &std::path::Path, schema: &serde_json::Value) -> Task {
    let tasks = dir.join("run").join("tasks");
    std::fs::create_dir_all(&tasks).unwrap();
    std::fs::write(tasks.join("t.schema.json"), schema.to_string()).unwrap();
    Task {
        id: "t".into(),
        label: "lens:t".into(),
        model: "opus".into(),
        prompt_file: tasks.join("t.md"),
        schema_file: tasks.join("t.schema.json"),
        answer_file: dir.join("run").join("answers").join("t.json"),
        agent_type: Some("rust-reviewer".into()),
        consumer_agent: None,
        kind: None,
        needs_skills: None,
    }
}

pub(super) fn refusal(target: &str) -> Denial {
    Denial {
        tool: "read".into(),
        target: target.into(),
        permission: "external_directory".into(),
    }
}

/// A run in `cwd` that gave no answer after the host refused it `targets`; `looked`, another of its
/// tool uses went through.
pub(super) fn denied_in(targets: &[&str], looked: bool, cwd: &Path) -> AgentError {
    AgentError::Denied {
        denials: targets.iter().map(|t| refusal(t)).collect(),
        looked,
        cwd: cwd.to_path_buf(),
        stderr: "warn: slow".into(),
        stdout: "Out of turns.".into(),
        spent: Box::default(),
    }
}

/// [`denied_in`] a repository of its own.
pub(super) fn denied(targets: &[&str], looked: bool) -> AgentError {
    denied_in(targets, looked, Path::new("/work/repo"))
}

/// A schema that lets an answer say it could not look.
pub(super) fn blockable() -> serde_json::Value {
    serde_json::json!({"type": "object", "properties": {"findings": {"type": "array"}, "blocked": {"type": "object"}}})
}

pub(super) fn reply(denials: &[&str]) -> AgentReply {
    AgentReply {
        structured: Some(serde_json::json!({"findings": []})),
        text: None,
        usage: None,
        cost_usd: None,
        denials: denials.iter().map(|&d| d.to_owned()).collect(),
        identity: None,
    }
}

mod answered;
mod could_not_look;
mod home;
mod incidental;
