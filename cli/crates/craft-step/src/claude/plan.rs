//! A task's launch plan as the binary hands it the Claude Code Workflow driver (realm @nick/craft,
//! node #841): the agent and model by Claude Code's names, the deadline, and what to do when the
//! agent fails. The driver runs the plan as it is and keeps no table of its own.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::plugin::unprefixed;

/// craft's lean task agent (`integrations/claude-code/agents/review-task.md`): no Skill or MCP
/// tool and no consumer CLAUDE.md, so a task's prompt is all it loads; a task it fails runs the
/// same prompt on the default agent, only costlier.
pub const TASK_AGENT: &str = "craft:review-task";

/// The task kinds whose prompt needs the default agent's tools: the memory's recall (the Skill
/// tool, MCP servers, the harness's memory) and the index warm-up.
const DEFAULT_KINDS: [&str; 2] = ["recall", "warmup"];

/// The ceiling of the floor below which a fallback is not launched into what is left of a task's
/// deadline: under a minute, against live answers in tens of seconds, mostly buys a slot to time
/// out in.
const FLOOR_MS: u64 = 60_000;

/// What the driver does when the plan's agent answers nothing or throws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fallback {
    /// Nothing: a consumer repository's own agent (an extra lens), or a task already on the
    /// default agent.
    None,
    /// The same prompt on the default agent, the run said weaker: the agent's rubric is lost.
    DefaultDegraded,
    /// The same prompt on the default agent, only costlier: a log line, never a degraded note.
    DefaultQuiet,
}

/// One task's plan. `agent` `None` is the default agent; with a fallback other than
/// [`Fallback::None`] that run already stands in for `instead_of`, which could not be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub agent: Option<String>,
    pub model: Option<String>,
    pub deadline_ms: u64,
    /// A fallback is not launched once less than this is left of the deadline.
    pub floor_ms: u64,
    pub fallback: Fallback,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead_of: Option<String>,
}

/// A task's deadline by its kind, armed at its first dispatch and shared by its fallback: the
/// scout's 15 minutes, and the 15 of what other tasks wait on beside it, a lens's 90 — a single lens legitimately ran 46 — and 30 for the rest.
#[must_use]
pub fn deadline_ms(kind: Option<&str>) -> u64 {
    match kind.unwrap_or_default() {
        "scout" | "recall" | "warmup" | "touched" => 900_000,
        "lens" | "criticLens" | "extra" | "seam" | "dimension" => 5_400_000,
        _ => 1_800_000,
    }
}

/// The floor of a deadline of `total` ms: a minute, or half of a shorter budget, so a short
/// budget keeps its fallback.
#[must_use]
pub fn floor_ms(total: u64) -> u64 {
    FLOOR_MS.min(total / 2)
}

/// The host-neutral agent tokens (`craft_review::agent::AgentKind`) by the Claude Code agent each
/// names: the plugin registers its agents only under its prefix. The audit's Rust dimensions run
/// on the agents the retired rust-audit workflow gave them (realm @nick/craft, node #774).
const SHIPPED: [(&str, &str); 5] = [
    ("rust-reviewer", "craft:rust-reviewer"),
    ("nix-reviewer", "craft:nix-reviewer"),
    ("rust-security-scanner", "craft:rust-security-scanner"),
    ("rust-miri", "craft:rust-miri"),
    (
        "rust-architecture-reviewer",
        "craft:rust-architecture-reviewer",
    ),
];

/// The Claude Code agent a task's host-neutral agent token names; `None` for a token the plugin
/// does not ship.
#[must_use]
pub fn shipped(token: &str) -> Option<&'static str> {
    SHIPPED.iter().find(|(t, _)| *t == token).map(|(_, a)| *a)
}

/// The agent of this plugin's that `agent` names, as a plan names it now: the notes a run keeps
/// hold the name of then, under whichever of the plugin's names it was installed.
fn own(agent: &str) -> Option<&'static str> {
    let bare = unprefixed(agent)?;
    agents().find(|a| unprefixed(a) == Some(bare))
}

/// Whether `agent` is one this plugin ships, its lean task agent included.
#[must_use]
pub fn is_shipped(agent: &str) -> bool {
    own(agent).is_some()
}

/// Whether `agent` is the plugin's lean task agent.
#[must_use]
pub fn is_task_agent(agent: &str) -> bool {
    own(agent) == Some(TASK_AGENT)
}

/// Every Claude Code agent a plan can name of this plugin's own, its lean task agent first.
pub fn agents() -> impl Iterator<Item = &'static str> {
    std::iter::once(TASK_AGENT).chain(SHIPPED.iter().map(|(_, a)| *a))
}

/// Claude Code's name of a model token: its own names.
fn host_model(token: &str) -> Option<String> {
    ["opus", "sonnet", "haiku"]
        .contains(&token)
        .then(|| token.to_owned())
}

/// The plan of the task `task`, as the step wires it, where `retired(agent)` says the agent could
/// not launch earlier in the run.
#[must_use]
pub fn plan(task: &Value, retired: impl Fn(&str) -> bool) -> Plan {
    let field = |k: &str| task.get(k).and_then(Value::as_str);
    let kind = field("kind");
    let deadline = deadline_ms(kind);
    let on = |agent: Option<String>, model: Option<String>, fallback, instead_of| Plan {
        agent,
        model,
        deadline_ms: deadline,
        floor_ms: floor_ms(deadline),
        fallback,
        instead_of,
    };
    // The reviewed repository's own agent: its own model, and no generic stand-in for it.
    if let Some(name) = field("consumerAgent") {
        return on(Some(name.to_owned()), None, Fallback::None, None);
    }
    let model = field("model").and_then(host_model);
    let (named, fallback) = match field("agentType") {
        Some(token) => match shipped(token) {
            Some(name) => (name.to_owned(), Fallback::DefaultDegraded),
            None => {
                return on(
                    None,
                    model,
                    Fallback::DefaultDegraded,
                    Some(token.to_owned()),
                );
            }
        },
        None if kind.is_some_and(|k| !DEFAULT_KINDS.contains(&k)) => {
            (TASK_AGENT.to_owned(), Fallback::DefaultQuiet)
        }
        None => return on(None, model, Fallback::None, None),
    };
    if retired(&named) {
        on(None, model, fallback, Some(named))
    } else {
        on(Some(named), model, fallback, None)
    }
}

#[cfg(test)]
mod tests;
