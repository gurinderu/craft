//! A run started with the reviewer's allowed lenses (realm @nick/craft, node #844), and what its
//! state says.
#![allow(dead_code, reason = "each test crate uses its own part of these")]

use std::path::{Path, PathBuf};

use craft_review::step::{self, StartOptions};
use serde_json::Value;

/// A run over `repo` started with `allowed` and as `with` sets the rest: its directory and the
/// start's step.
pub fn start(
    repo: &Path,
    out: &Path,
    allowed: Option<&[&str]>,
    with: impl FnOnce(StartOptions) -> StartOptions,
) -> (PathBuf, Value) {
    let s = step::start(&with(StartOptions {
        allowed: allowed.map(|a| a.iter().map(|l| (*l).to_owned()).collect()),
        ..super::opts(repo, out)
    }))
    .unwrap();
    (out.join("run"), s)
}

pub fn state(run: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap()
}

pub fn notes(state: &Value) -> String {
    state["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A reviewer the project declares under `.claude/agents`, which discovery picks.
pub fn declare_reviewer(repo: &Path) {
    declare(repo, "reviewer");
}

/// A reviewer named `name` the project declares under `.claude/agents`, which discovery picks.
pub fn declare(repo: &Path, name: &str) {
    declare_as(
        repo,
        name,
        "description: Cold review of a finished batch. Not for writing fixes.\ntools: Read, Grep, Bash",
    );
}

/// An agent named `name` the project declares under `.claude/agents`, its frontmatter beside its
/// name `fields`.
pub fn declare_as(repo: &Path, name: &str, fields: &str) {
    let agents = repo.join(".claude").join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::write(
        agents.join(format!("{name}.md")),
        format!("---\nname: {name}\n{fields}\n---\nBody.\n"),
    )
    .unwrap();
}

/// One submit answering `given`, each of `died` (`<task id>=<line>`) saying what its agent last
/// wrote.
pub fn died(run: &Path, given: &Value, died: &[&str]) -> Value {
    let died: Vec<String> = died.iter().map(|d| (*d).to_owned()).collect();
    step::submit_with(
        run,
        given.as_object(),
        &step::Said {
            died: &died,
            ..step::Said::default()
        },
    )
    .unwrap()
}

/// The run to its end, every task answered with nothing: the finished step and its report.
pub fn finish(run: &Path, mut s: Value) -> (Value, String) {
    while s.get("done") == Some(&serde_json::json!(false)) {
        let all: serde_json::Map<String, Value> = super::ids(&s)
            .into_iter()
            .map(|id| {
                let a = if id.starts_with("verify-") {
                    super::verdict(false)
                } else {
                    super::lens("x", &[])
                };
                (id, a)
            })
            .collect();
        s = super::submit(run, Value::Object(all));
    }
    let report = std::fs::read_to_string(s.get("report").and_then(Value::as_str).unwrap()).unwrap();
    (s, report)
}
