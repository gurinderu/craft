//! The backstop of a memory recall the host's tasks cannot make (realm @nick/craft, node #923): a
//! repository that pins an MCP store, a host whose recall task has none of the store's tools, and a
//! launcher that gave no memory of its own — refused before any task runs, the fix named, never
//! judged silently without the project's decisions, rules and deferred questions.

use std::path::{Path, PathBuf};

use super::HostKind;
use super::host::Host;
use super::opencode::recall_agent_listed;

/// The environment variable that pins the memory backend ahead of any file.
pub(crate) const ENV: &str = "CRAFT_MEMORY";

/// The files a `craft-memory:` line is read from, in order, at the repository's top level.
const FILES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];

/// A pinned memory backend and where it was read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Pinned {
    pub(crate) value: String,
    pub(crate) from: String,
}

impl Pinned {
    /// Whether it pins an MCP store: `mcp`, `mcp <server>` or `mcp <server> <store>` (the memory
    /// skill's rule 1; more words are no value at all).
    pub(crate) fn mcp(&self) -> bool {
        let words: Vec<&str> = self.value.split_whitespace().collect();
        words.first() == Some(&"mcp") && words.len() <= 3
    }
}

/// The backend `root` pins as the memory skill reads it: `env` when set and not blank, else the
/// first `craft-memory:` line of AGENTS.md, else of CLAUDE.md.
pub(crate) fn pinned(env: Option<&str>, root: &Path) -> Option<Pinned> {
    if let Some(value) = env.map(str::trim).filter(|v| !v.is_empty()) {
        return Some(Pinned {
            value: value.to_owned(),
            from: ENV.to_owned(),
        });
    }
    FILES.iter().find_map(|file| {
        let text = std::fs::read_to_string(root.join(file)).ok()?;
        let value = text
            .lines()
            .find_map(|l| l.trim_start().strip_prefix("craft-memory:"))?;
        Some(Pinned {
            value: value.trim().to_owned(),
            from: format!("the craft-memory line in {file}"),
        })
    })
}

/// Why `host`'s recall task cannot reach an MCP store, `None` when it can.
fn unreachable(host: &Host) -> Option<&'static str> {
    match host.kind {
        HostKind::Pi => Some("pi runs each task with no MCP server"),
        HostKind::Codex => {
            Some("a `codex exec` task is not known to reach the session's MCP servers")
        }
        HostKind::OpenCode => (!recall_agent_listed(host.agents.as_deref())).then_some(
            "this OpenCode does not list craft's `memory-recall` agent, the one agent with the store's tools",
        ),
    }
}

/// The store `root` pins (`env` read before the files) and why `host`'s recall cannot reach it,
/// when its launcher gave no memory (`gave`); `None` when the run may go on.
pub(super) fn blocked(
    host: &Host,
    root: &Path,
    env: Option<&str>,
    gave: bool,
) -> Option<(Pinned, &'static str)> {
    if gave {
        return None;
    }
    let pin = pinned(env, root).filter(Pinned::mcp)?;
    Some((pin, unreachable(host)?))
}

/// The refusal of a start in `root` whose recall cannot reach the MCP store it pins (`env` read
/// before the files) and whose launcher gave no memory (`gave`: `--no-recall` or
/// `--prior-decisions`): one line naming the fix; `None` when the start may go on.
pub(crate) fn refusal(host: &Host, root: &Path, env: Option<&str>, gave: bool) -> Option<String> {
    let (pin, why) = blocked(host, root, env, gave)?;
    let install = if host.kind == HostKind::OpenCode {
        ", or install craft's `memory-recall` agent (the craft OpenCode package of this release, or integrations/opencode/install.sh)"
    } else {
        ""
    };
    Some(format!(
        "the project's memory is pinned to `{}` ({}), and this run's recall cannot reach it: {why}. Recall it in your own session and pass the records with `--prior-decisions <file> --no-recall`{install}",
        pin.value, pin.from
    ))
}

/// The top level of the working tree `repo` is in, where the pin is read.
pub(super) fn top(repo: &Path) -> PathBuf {
    craft_review::git::toplevel(repo).unwrap_or_else(|_| repo.to_path_buf())
}

/// [`refusal`] for a start reviewing `repo`: the pin read at its top level, `CRAFT_MEMORY` first.
pub(crate) fn refusal_in(host: &Host, repo: &Path, gave: bool) -> Option<String> {
    refusal(host, &top(repo), std::env::var(ENV).ok().as_deref(), gave)
}

mod resumed;
pub(crate) use resumed::resume_refusal_in;
#[cfg(test)]
pub(crate) use resumed::{resume_refusal, saved};

#[cfg(test)]
#[path = "pinned_tests.rs"]
mod tests;
