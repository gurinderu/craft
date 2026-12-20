//! What the `opencode` host needs before its first task and for each (realm @nick/craft, nodes
//! #499, #502): an opencode whose agents include craft's read-only `review-task`; and the agent
//! each task runs as — `rust-reviewer` for its own tasks, `review-task` with the Claude Code
//! agent's body for every other, and for a `rust-reviewer` task when that agent is missing, said
//! degraded.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use craft_agent::opencode::{OpenCode, Server, server};

use super::identity::task_env;
use super::reads::{Reads, reads_of};
use super::task::Task;

/// Bound for a single OpenCode preflight probe (`--version`, `debug agents`, `agent list`).
const SAY_WITHIN: Duration = Duration::from_secs(30);

/// The read-only agent every task without one of its own runs on.
pub(crate) const TASK_AGENT: &str = "review-task";
/// The memory recall's agent: read-only as `review-task` is, but with the memory store's tools —
/// the session's MCP servers' and plugins' — which `review-task` cuts (realm @nick/craft, node #923).
pub(crate) const RECALL_AGENT: &str = "memory-recall";
/// The task kind the memory recall is.
const RECALL_KIND: &str = "recall";
/// The binary's agent kinds that run on an opencode agent of the same name.
pub(crate) const OWN_AGENTS: [&str; 1] = ["rust-reviewer"];

/// The agent a task runs as, and why it runs weaker than asked when it does.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Placement {
    pub(crate) agent: String,
    /// Runs on an agent of its own, whose prompt is its rubric: no body goes first.
    pub(crate) own: bool,
    pub(crate) degraded: Option<String>,
}

/// Whether opencode lists craft's recall agent (`None`: unknown, so it is taken as there).
pub(crate) fn recall_agent_listed(agents: Option<&[String]>) -> bool {
    agents.is_none_or(|list| list.iter().any(|a| a == RECALL_AGENT))
}

/// Whether `task` is the memory recall of the repository at `repo` and that repository pins an MCP
/// store: only such a recall runs on [`RECALL_AGENT`]; one of a harness, repository or no store
/// runs on `review-task` as any task does, with its shell and its reads outside the repository
/// (realm @nick/craft, node #923).
pub(crate) fn mcp_recall(task: &Task, repo: &Path) -> bool {
    task.consumer_agent.is_none()
        && task.kind.as_deref() == Some(RECALL_KIND)
        && craft_review::memory::pin::pinned_in(repo).is_some_and(|p| p.mcp())
}

/// Where `task` runs, given the agents opencode lists (`None`: unknown, so each is taken as there):
/// the memory recall of a pinned MCP store (`mcp_recall`, [`mcp_recall`]) on [`RECALL_AGENT`], else
/// on `review-task` said degraded.
pub(crate) fn placement(task: &Task, agents: Option<&[String]>, mcp_recall: bool) -> Placement {
    if mcp_recall {
        let listed = recall_agent_listed(agents);
        // Its own agent reads nothing outside the repository, the run's files included: the
        // prompt and schema go in the message, as for craft's own lens agents.
        return Placement {
            agent: if listed { RECALL_AGENT } else { TASK_AGENT }.to_owned(),
            own: listed,
            degraded: (!listed).then(|| RECALL_AGENT.to_owned()),
        };
    }
    let own = task
        .consumer_agent
        .is_none()
        .then_some(task.agent_type.as_deref())
        .flatten()
        .filter(|a| OWN_AGENTS.contains(a));
    match own {
        Some(a) if agents.is_none_or(|list| list.iter().any(|l| l == a)) => Placement {
            agent: a.to_owned(),
            own: true,
            degraded: None,
        },
        _ => Placement {
            agent: TASK_AGENT.to_owned(),
            own: false,
            degraded: own.map(str::to_owned),
        },
    }
}

/// The text an OpenCode command printed on stdout, or why it could not be run.
async fn stdout_of(oc: &OpenCode, args: &[&str], cwd: &Path) -> Result<String, String> {
    let out = oc.said_output(args, cwd, SAY_WITHIN).await.map_err(|e| {
        format!(
            "`{} {}` could not run: {e}",
            oc.command.display(),
            args.join(" ")
        )
    })?;
    if !out.status.success() {
        // What opencode wrote reaches the run's answer and log: plain, one line.
        let said = craft_review::plain::line(&String::from_utf8_lossy(&out.stderr));
        return Err(format!(
            "`{} {}` failed: {said}",
            oc.command.display(),
            args.join(" "),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What `opencode --version` prints, run locally without starting or contacting a server.
pub(crate) async fn version_of(command: &Path, repo: &Path) -> Result<String, String> {
    let oc = OpenCode {
        command: command.to_path_buf(),
        ..OpenCode::default()
    };
    stdout_of(&oc, &["--version"], repo).await
}

/// The major version in `opencode --version`'s words (`opencode v2.2.7`, `1.19.5`).
pub(super) fn major_of(said: &str) -> Option<u64> {
    let word = said.split_whitespace().find(|w| {
        w.trim_start_matches('v')
            .starts_with(|c: char| c.is_ascii_digit())
    })?;
    word.trim_start_matches('v').split('.').next()?.parse().ok()
}

/// The agents `opencode debug agents` lists (2.x), by id; `None` when the list cannot be read.
fn agents_of(list: &serde_json::Value) -> Option<Vec<String>> {
    let ids = list
        .as_array()?
        .iter()
        .filter_map(|a| a.get("id").and_then(serde_json::Value::as_str))
        .map(str::to_owned)
        .collect();
    Some(ids)
}

/// Each agent `opencode debug agents` lists (2.x) by the model it names of its own — `{providerID,
/// id}`, as 2.5.1 resolves an agent's `model` (observed), or a `provider/model` string —, `None`
/// for one naming none (no `model`, or `null`), which runs on the configuration's; an agent whose
/// `model` reads as neither is left out, its model unknown; `None` when the list cannot be read.
fn models_of(list: &serde_json::Value) -> Option<super::identity::AgentModels> {
    let own = |m: &serde_json::Value| -> Option<String> {
        if let Some(named) = m.as_str() {
            return Some(named.to_owned()).filter(|n| !n.is_empty());
        }
        let provider = m.get("providerID")?.as_str()?;
        let id = m.get("id")?.as_str()?;
        Some(format!("{provider}/{id}"))
    };
    let models = list
        .as_array()?
        .iter()
        .filter_map(|a| {
            let id = a.get("id")?.as_str()?.to_owned();
            match a.get("model").filter(|m| !m.is_null()) {
                None => Some((id, None)),
                Some(m) => Some((id, Some(own(m)?))),
            }
        })
        .collect();
    Some(models)
}

/// [`models_of`] the agent list `said` (`opencode debug agents`, 2.x); `None` when it is no JSON.
pub(super) fn models_in(said: &str) -> Option<super::identity::AgentModels> {
    models_of(&serde_json::from_str(said).ok()?)
}

/// The agents a 1.x `run --agent` runs as named, from `opencode agent list`: one `<name> (<mode>)`
/// line each, between the permission tables it prints. A `subagent` is left out — 1.19.5 runs the
/// default agent, which writes, in its place (observed) — so a task of one runs on `review-task`.
fn agents_listed(said: &str) -> Option<Vec<String>> {
    let names: Vec<String> = said
        .lines()
        .filter_map(|l| l.strip_suffix(')')?.split_once(" ("))
        .filter(|(name, mode)| !name.contains(' ') && ["primary", "all"].contains(mode))
        .map(|(name, _)| name.to_owned())
        .collect();
    (!names.is_empty()).then_some(names)
}

/// What a review runs on in this opencode: the agents it lists (`None` when the list cannot be
/// read), what craft's own among them may read outside the repository where 2.x lists it, and the
/// dedicated ephemeral OpenCode 2.x server started for this run (`None` on 1.x).
#[derive(Debug, Default)]
pub(crate) struct Ready {
    pub(crate) agents: Option<Vec<String>>,
    pub(crate) reads: Reads,
    /// What `opencode --version` said.
    pub(crate) version: String,
    /// Dedicated ephemeral server for OpenCode 2.x runs (realm @nick/craft, node #1049).
    pub(crate) server: Option<Arc<Server>>,
}

/// Why a review cannot run on an opencode without `review-task`.
fn no_task_agent() -> String {
    format!(
        "the craft OpenCode agents are not installed or are out of date: on OpenCode 2.x add the craft package of this release (`opencode plugin add git+https://github.com/gurinderu/craft#opencode-v{}`), or rerun integrations/opencode/install.sh (this opencode has no `{TASK_AGENT}` agent, which every review task runs on read-only)",
        env!("CARGO_PKG_VERSION")
    )
}

/// The agents a delegating OpenCode listed (`--agents`, comma-separated), or why the review
/// cannot run on them: fail closed — no list, or one without `review-task`, runs nothing
/// (realm @nick/craft, node #627).
pub(crate) fn delegated(list: Option<&str>) -> Result<Vec<String>, String> {
    let list = list.ok_or("--delegate needs --agents, the agents the delegating OpenCode lists")?;
    let agents: Vec<String> = list
        .split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(str::to_owned)
        .collect();
    if agents.iter().any(|a| a == TASK_AGENT) {
        Ok(agents)
    } else {
        Err(no_task_agent())
    }
}

/// The opencode a review can run on, or why it cannot run: an opencode without `review-task`
/// would run every task on another agent or fail it. On 2.x, craft starts its own ephemeral
/// `opencode serve` with project configuration disabled and passes `--server <url>` to `debug
/// agents` and every subsequent command (realm @nick/craft, nodes #985, #990, #1020, #1049). On
/// 1.x, `review-task` runs as named only as a `mode: all` agent (1.19.5 puts a subagent named to
/// `run --agent` on its default agent, which writes; observed). `log` hears a list it could not
/// read.
pub(crate) async fn preflight(
    command: &Path,
    version: &str,
    repo: &Path,
    root: &Path,
    log: &dyn Fn(&str),
    stop: &tokio::sync::watch::Receiver<Option<u8>>,
) -> Result<Ready, super::ReadyError> {
    let Some(major) = major_of(version) else {
        return Err(super::ReadyError::Refused(format!(
            "`{} --version` said {:?}, not a version",
            command.display(),
            version.trim()
        )));
    };
    let mut env = task_env(root);
    let owned_server = if major >= 2 {
        let mut stop_rx = stop.clone();
        let server = tokio::select! {
            biased;
            code = super::wait_stop(&mut stop_rx) => return Err(super::ReadyError::Signalled(code)),
            started = Server::start(command, repo, &env, server::DEFAULT_STARTUP_TIMEOUT) => {
                started.map_err(|e| super::ReadyError::Refused(craft_review::plain::line(&e.to_string())))?
            }
        };
        env.extend(server.client_env());
        Some(server)
    } else {
        None
    };
    let oc = OpenCode {
        command: command.to_path_buf(),
        env,
        server: owned_server.as_ref().map(|s| s.url().to_owned()),
        ..OpenCode::default()
    };
    let list: &[&str] = if major >= 2 {
        &["debug", "agents"]
    } else {
        &["agent", "list"]
    };
    let mut stop_rx = stop.clone();
    let said = tokio::select! {
        biased;
        code = super::wait_stop(&mut stop_rx) => {
            if let Some(server) = &owned_server {
                server.shutdown().await;
            }
            return Err(super::ReadyError::Signalled(code));
        }
        out = stdout_of(&oc, list, repo) => out
            .map_err(|e| log(&format!("⚠️ opencode's agents could not be listed ({e}); each task runs on its agent unchecked")))
            .ok(),
    };
    let json = said
        .as_deref()
        .filter(|_| major >= 2)
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok());
    let reads = json.as_ref().map(reads_of).unwrap_or_default();
    let agents = match &json {
        Some(list) => agents_of(list),
        None => said
            .as_deref()
            .filter(|_| major < 2)
            .and_then(agents_listed),
    };
    if let Some(list) = &agents
        && !list.iter().any(|a| a == TASK_AGENT)
    {
        if let Some(server) = &owned_server {
            server.shutdown().await;
        }
        return Err(super::ReadyError::Refused(no_task_agent()));
    }
    // A 1.x list that could not be read is taken as `review-task` alone: a subagent named to its
    // `run` would run as the writable default agent, so none is ever named there.
    let agents = agents.or_else(|| (major < 2).then(|| vec![TASK_AGENT.to_owned()]));
    Ok(Ready {
        agents,
        reads,
        version: version.to_owned(),
        server: owned_server.map(Arc::new),
    })
}

#[cfg(test)]
#[path = "opencode_recall_tests.rs"]
mod recall_tests;
#[cfg(test)]
#[path = "opencode_tests.rs"]
mod tests;
