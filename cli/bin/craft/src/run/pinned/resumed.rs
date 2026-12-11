//! A resume whose memory recall is still to run, on a host that cannot reach the MCP store the
//! repository pins (realm @nick/craft, node #923): a resume takes no memory flags, so it is refused
//! and told the host to resume on.

use std::path::Path;

use serde_json::Value;

use super::super::host::Host;
use super::{ENV, blocked, top};

/// What the run saved in `dir` says of its memory: whether its recall is a task still pending,
/// and whether its launcher gave records of its own. Every kind's state names its tasks by `kind`
/// and `state`; the review keeps the launcher's records in `memory.passed`, the triage and the
/// audit in `args.priorDecisions`.
pub(crate) fn saved(dir: &Path) -> (bool, bool) {
    let Some(state) = std::fs::read_to_string(dir.join("state.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return (false, false);
    };
    let at = |path: &str| state.pointer(path).filter(|v| !v.is_null());
    let pending = at("/tasks").and_then(Value::as_array).is_some_and(|ts| {
        ts.iter().any(|t| {
            t.get("kind").and_then(Value::as_str) == Some("recall")
                && t.get("state").and_then(Value::as_str) == Some("pending")
        })
    });
    let gave = at("/memory/passed").is_some() || at("/args/priorDecisions").is_some();
    (pending, gave)
}

/// The refusal of a resume of the run in `dir` over `root` whose recall is still to run on a host
/// that cannot reach the MCP store `root` pins (`env` first), its launcher having given no records:
/// a resume takes no memory flags, so the fix is the host it resumes on (realm @nick/craft, #923).
pub(crate) fn resume_refusal(
    host: &Host,
    root: &Path,
    env: Option<&str>,
    dir: &Path,
) -> Option<String> {
    let (pending, gave) = saved(dir);
    let (pin, why) = blocked(host, root, env, gave || !pending)?;
    Some(format!(
        "the project's memory is pinned to `{}` ({}), and this run's recall has not run yet but cannot reach it here: {why}. Resume it on a host whose recall reaches the store — an OpenCode listing craft's `memory-recall` agent, or Claude Code",
        pin.value, pin.from
    ))
}

/// [`resume_refusal`] for the run in `dir` over `repo`.
pub(crate) fn resume_refusal_in(host: &Host, repo: &Path, dir: &Path) -> Option<String> {
    resume_refusal(host, &top(repo), std::env::var(ENV).ok().as_deref(), dir)
}
