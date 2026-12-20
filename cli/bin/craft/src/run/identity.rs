//! What a run's host says of itself once, for every attempt line it writes (realm @nick/craft,
//! node #89): its version, and the model it runs a task on whose request names none — the task's
//! agent's own model, else the configuration's. No host says which model answered, so a later
//! round's shadow knows a lens's model by what was asked of which host; what a host cannot say
//! stays unknown, never guessed. OpenCode is asked as its tasks are run ([`Via`]): the same CLI,
//! environment, directory and dedicated per-run `--server <url>` ([`craft_agent::opencode::Server`],
//! realm @nick/craft, nodes #1020, #1049), so the ask and every task reach craft's own ephemeral
//! server without touching or autostarting the user's background service. A task run any other way
//! than the ask was is taken to have reached another server, its model unknown.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use craft_agent::opencode::OpenCode;

use super::HostKind;
use super::host::Host;

/// Each agent a host lists by the model it names of its own, `None` when it names none and runs
/// on the configuration's.
pub(crate) type AgentModels = BTreeMap<String, Option<String>>;

/// How a host's tasks are run: its CLI, the environment on top of craft's own, the directory, and
/// the dedicated server URL when craft owns an OpenCode 2.x server for the run.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Via {
    pub(crate) command: PathBuf,
    pub(crate) env: Vec<(String, String)>,
    pub(crate) cwd: PathBuf,
    pub(crate) server: Option<String>,
}

impl std::fmt::Debug for Via {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Via")
            .field("command", &self.command)
            .field(
                "env",
                &craft_agent::opencode::server::redacted_env(&self.env),
            )
            .field("cwd", &self.cwd)
            .field("server", &self.server)
            .finish()
    }
}

/// The environment every task process is given on top of craft's own: the plugin root `root`.
pub(crate) fn task_env(root: &Path) -> Vec<(String, String)> {
    vec![("CLAUDE_PLUGIN_ROOT".to_owned(), root.display().to_string())]
}

impl Via {
    /// How `host`'s tasks run in `cwd` under the plugin root `root`.
    pub(crate) fn tasks(host: &Host, root: &Path, cwd: &Path) -> Self {
        Self {
            command: host.command.clone(),
            env: host.task_env(root),
            cwd: cwd.to_path_buf(),
            server: host.opencode_server_url(),
        }
    }

    /// The OpenCode backend that runs this way.
    pub(crate) fn opencode(&self) -> OpenCode {
        OpenCode {
            command: self.command.clone(),
            env: self.env.clone(),
            server: self.server.clone(),
            ..OpenCode::default()
        }
    }
}

/// The host's version and the models it runs a task naming none on, each `None` when it could not
/// say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) version: Option<String>,
    /// The configuration's model, which an agent naming none of its own runs on.
    pub(crate) default_model: Option<String>,
    /// The agents' own models, as `opencode debug agents` resolves them; `None` when no list was
    /// read.
    pub(crate) agent_models: Option<AgentModels>,
    /// How the host was asked the models above; `None` when it was asked nothing.
    pub(crate) asked: Option<Via>,
}

/// What OpenCode 2.x is asked its configuration and its agents by, as its tasks are run —
/// through craft's dedicated per-run `--server <url>` ([`Via`], [`craft_agent::opencode::Server`]),
/// reaching the same ephemeral server every task reaches.
const CONFIG: [&str; 2] = ["debug", "config"];
const AGENTS: [&str; 2] = ["debug", "agents"];

/// How long the host is given to say one thing of itself.
const SAY_WITHIN: Duration = Duration::from_secs(30);

/// Whether every tier a task may name maps to a model of the host's: then no request names none.
fn all_named(host: &Host) -> bool {
    super::models::TIERS
        .iter()
        .all(|t| host.models.contains_key(*t))
}

fn two(id: &Identity) -> bool {
    id.version
        .as_deref()
        .and_then(super::opencode::major_of)
        .is_some_and(|m| m >= 2)
}

/// The identity of `host` as its tasks run in `repo` under the plugin root `root`, its version as
/// its preflight read it. Only a 2.x OpenCode is asked more, not when every tier maps to a model:
/// its configuration's model and its agents' own, each command spawned as a task's `opencode run`
/// is ([`Via`], [`OpenCode::said`]) against craft's dedicated per-run server — dropping the
/// future stops the ask's own processes while the server's lifecycle stays owned by the run. The
/// binary asks Codex
/// and pi for nothing beyond their tasks, nor a 1.x OpenCode, so theirs stays unknown and every
/// read of theirs is kept. A delegated OpenCode runs each task in the session that delegated it,
/// whose model is that session's: both unknown.
pub(crate) async fn of(host: &Host, (repo, root): (&Path, &Path)) -> Identity {
    if host.delegate.is_some() {
        return Identity::default();
    }
    let mut id = Identity::known(host.identity.version.clone());
    if host.kind == HostKind::OpenCode && two(&id) && !all_named(host) {
        let via = Via::tasks(host, root, repo);
        let oc = via.opencode();
        let config = oc.said(&CONFIG, repo, SAY_WITHIN).await;
        id.default_model = config.as_deref().and_then(opencode_default);
        let agents = oc.said(&AGENTS, repo, SAY_WITHIN).await;
        id.agent_models = agents.as_deref().and_then(super::opencode::models_in);
        id.asked = Some(via);
    }
    id
}

impl Identity {
    /// What a preflight read: the version, its spaces and controls cut, nothing asked yet.
    pub(crate) fn known(version: Option<String>) -> Self {
        Self {
            version: version
                .map(|v| craft_review::plain::line(v.trim()))
                .filter(|v| !v.is_empty()),
            ..Self::default()
        }
    }

    /// The model a task on `agent`, run `via`, runs on when its request names none: the agent's
    /// own, else the configuration's; `None` when unknown — the task run any other way than the
    /// host was asked, so it may have reached another server; no agent list read; an agent it
    /// does not name; or a configuration that named none.
    pub(crate) fn default_for(&self, agent: Option<&str>, via: Option<&Via>) -> Option<String> {
        if via.is_none() || self.asked.as_ref() != via {
            return None;
        }
        let Some(agent) = agent else {
            return self.default_model.clone();
        };
        match self.agent_models.as_ref()?.get(agent)? {
            Some(own) => Some(own.clone()),
            None => self.default_model.clone(),
        }
    }

    /// The one note of a run whose OpenCode could not say what its reads are judged by, saying
    /// which reads the shadow keeps for it; `None` when it said all a task may need, or is not
    /// OpenCode run by craft.
    pub(crate) fn note(&self, host: &Host) -> Option<String> {
        if host.kind != HostKind::OpenCode || host.delegate.is_some() {
            return None;
        }
        if self.version.is_none() {
            return Some("OpenCode did not say its version: the shadow of narrowing keeps every read of this run".to_owned());
        }
        if all_named(host) {
            return None;
        }
        let (unsaid, kept) = if !two(self) {
            (
                "OpenCode 1.x is not asked the model it runs a task on",
                "whose request names no model",
            )
        } else if self.agent_models.is_none() {
            (
                "OpenCode's agents could not be listed, so the model it runs a task on is unknown",
                "whose request names no model",
            )
        } else if self.default_model.is_none() {
            (
                "OpenCode did not say the model of its configuration, which an agent naming none of its own runs on",
                "whose request and agent name no model",
            )
        } else {
            return None;
        };
        Some(format!(
            "{unsaid}: the shadow of narrowing keeps every read of a task {kept}"
        ))
    }
}

/// The model `opencode debug config` resolves its configuration to: the `model` of the last
/// layer that names one — `provider/model`, or `{providerID, model}` as 2.x writes it.
fn opencode_default(config: &str) -> Option<String> {
    let layers: serde_json::Value = serde_json::from_str(config).ok()?;
    let model = |layer: &serde_json::Value| -> Option<String> {
        let m = layer.get("info")?.get("model")?;
        if let Some(named) = m.as_str() {
            return Some(named.to_owned());
        }
        let provider = m.get("providerID")?.as_str()?;
        let id = m.get("model")?.as_str()?;
        Some(format!("{provider}/{id}"))
    };
    let named = layers.as_array()?.iter().filter_map(model).next_back();
    named.filter(|m| !m.is_empty())
}

#[cfg(test)]
#[path = "identity_tests.rs"]
mod tests;
