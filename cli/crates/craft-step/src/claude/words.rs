//! The words a round's fallbacks are said in: the degraded notes the report carries, byte for
//! byte as the Workflow driver said them before the binary did (realm @nick/craft, nodes #113,
//! #116), and the driver's log lines.

use craft_store::js::JsStr;

/// How much of an agent's error a note quotes, in UTF-16 code units.
const QUOTED: usize = 160;

/// An agent's error as a note quotes it: its whitespace folded, trimmed, cut to [`QUOTED`] units.
#[must_use]
pub fn quote(said: &str) -> String {
    let one = said.js_split_whitespace().collect::<Vec<_>>().join(" ");
    let units: Vec<u16> = one.encode_utf16().take(QUOTED).collect();
    String::from_utf16_lossy(&units)
}

/// Whether an agent's error says its type is not registered: "not found" beside "agent type" or
/// the agent's name. A missing model, a file or tool not found inside the agent, or an HTTP 404
/// also say "not found", and do not retire the agent (realm @nick/craft, node #152).
#[must_use]
pub fn is_missing(said: &str, agent: &str) -> bool {
    let m = said.to_ascii_lowercase();
    m.contains("not found") && (m.contains("agent type") || said.contains(agent))
}

/// Why the default agent ran a task in its agent's place, as a note says it.
fn why(first: Option<&str>) -> String {
    first.map_or_else(
        || "the agent is not registered in this session, or it failed".to_owned(),
        |f| format!("the first {f}"),
    )
}

/// The note of `count` tasks on the shipped `agent` the default agent ran instead.
#[must_use]
pub fn shipped(round: u32, count: usize, agent: &str, first: Option<&str>) -> String {
    format!(
        "round {round}: {count} task(s) on `{agent}` ran on the default agent type instead, without its rubric ({}) — this run is weaker than a normal one, not broken.",
        why(first)
    )
}

/// The note of `count` tasks naming the agent `token` this plugin does not ship.
#[must_use]
pub fn unshipped(round: u32, count: usize, token: &str) -> String {
    format!(
        "round {round}: {count} task(s) named `{token}`, which this plugin does not ship, and ran on the default agent type — this run is weaker than a normal one, not broken."
    )
}

/// The log line of `count` tasks on the lean task `agent` the default agent ran instead.
#[must_use]
pub fn quiet(round: u32, count: usize, agent: &str, first: Option<&str>) -> String {
    format!(
        "round {round}: {count} task(s) on `{agent}` ran on the default agent type instead ({}) — the same prompt, so no weaker, only costlier: each such agent also loaded the session's skill listing and project instructions.",
        why(first)
    )
}

/// The log line of `agent` retired when the task `id` on it threw `said`.
#[must_use]
pub fn retired(id: &str, agent: &str, said: &str) -> String {
    format!(
        "⚠️ agent '{id}' as {agent} threw ({}) — {agent} could not launch: it and every later task of this run go to the default agent type",
        quote(said)
    )
}

/// The log line of the first task naming the agent `token` this plugin does not ship.
#[must_use]
pub fn unshipped_once(token: &str) -> String {
    format!(
        "⚠️ task agent '{token}' is not one this plugin ships — its tasks run on the default agent type"
    )
}

/// The log line of the run's launch-plan memo at `path` that could not be saved, `why` the
/// writer's words.
#[must_use]
pub fn memo_unsaved(path: &std::path::Path, why: &impl std::fmt::Display) -> String {
    format!(
        "⚠️ the run's launch-plan memo could not be saved in {} ({why}) — an agent that could not launch may be tried again, each try only costlier",
        path.display()
    )
}

/// The note of observations the driver sent that could not be read, `why` the reader's words.
#[must_use]
pub fn unread(why: &impl std::fmt::Display) -> String {
    format!(
        "the observations the driver sent of this round's tasks could not be read ({why}): part of this run may have run weaker than it reads."
    )
}

#[cfg(test)]
mod tests;
