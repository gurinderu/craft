//! What a run's host says of itself once, for every attempt line it writes (realm @nick/craft,
//! node #89): its version, and the model it runs a task on whose request names none — the task's
//! agent's own model, else the configuration's. No host says which model answered, so a later
//! round's shadow knows a lens's model by what was asked of which host; what a host cannot say
//! stays unknown, never guessed.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use craft_review::cancel::Cancel;

use super::HostKind;
use super::host::Host;

/// Each agent a host lists by the model it names of its own, `None` when it names none and runs
/// on the configuration's.
pub(crate) type AgentModels = BTreeMap<String, Option<String>>;

/// The host's version and the models it runs a task naming none on, each `None` when it could not
/// say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) version: Option<String>,
    /// The configuration's model, which an agent naming none of its own runs on.
    pub(crate) default_model: Option<String>,
    /// The agents' own models, as the preflight's agent list names them; `None` when no list was
    /// read.
    pub(crate) agent_models: Option<AgentModels>,
}

/// What OpenCode 2.x is asked its configuration by, on a private server of its own.
const STANDALONE_CONFIG: [&str; 3] = ["--standalone", "debug", "config"];

/// How long the host is given to say one thing of itself: a private server takes some seconds to
/// start (about 4 on 2.5.1, observed).
const SAY_WITHIN: Duration = Duration::from_secs(30);

/// What `command` printed for `args`, run in `cwd` with craft's environment and the plugin root
/// `root`, as the run's tasks are, when it succeeded within `limit` and no stop came through
/// `cancel`. It runs detached, in a session of its own: OpenCode `--standalone` starts a private
/// server, and an installation that wraps its binary in another process (npm's) leaves the client
/// a grandchild; past the limit, on the stop, or still holding the output once the command exited,
/// the whole group is stopped ([`crate::hook::bounded::output_until`]).
fn said_within(
    command: &Path,
    args: &[&str],
    (cwd, root): (&Path, &Path),
    (limit, cancel): (Duration, &Cancel),
) -> Option<String> {
    let mut cmd = Command::new(command);
    cmd.args(args)
        .current_dir(cwd)
        .env("CLAUDE_PLUGIN_ROOT", root);
    craft_review::cancel::detached(&mut cmd);
    let out = crate::hook::bounded::output_until(cmd, limit, cancel).ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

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

/// The identity of `host` as it runs in `repo` under the plugin root `root`, what its preflight
/// read already kept — OpenCode's version and its agents' own models —, a stop asked through
/// `cancel` ending the ask. Only a 2.x OpenCode is asked more: its configuration's model, on a
/// private server of its own (`--standalone`), never the user's background service, which a plain
/// `opencode debug config` connects to (observed on 2.5.1); not when every tier maps to a model.
/// craft asks Codex and pi for nothing beyond their tasks, nor a 1.x OpenCode, which has no such
/// flag, so theirs stays unknown and every read of theirs is kept. A delegated OpenCode runs each
/// task in the session that delegated it, whose model is that session's: both unknown.
pub(crate) fn of(host: &Host, (repo, root): (&Path, &Path), cancel: &Cancel) -> Identity {
    if host.delegate.is_some() {
        return Identity::default();
    }
    let mut id = host.identity.clone();
    id.version = id
        .version
        .map(|v| craft_review::plain::line(v.trim()))
        .filter(|v| !v.is_empty());
    if host.kind == HostKind::OpenCode && two(&id) && !all_named(host) {
        id.default_model = said_within(
            &host.command,
            &STANDALONE_CONFIG,
            (repo, root),
            (SAY_WITHIN, cancel),
        )
        .and_then(|c| opencode_default(&c));
    }
    id
}

impl Identity {
    /// What a preflight read: the version and the agents' own models, nothing asked yet.
    pub(crate) fn known(version: Option<String>, agent_models: Option<AgentModels>) -> Self {
        Self {
            version,
            default_model: None,
            agent_models,
        }
    }

    /// The model a task on `agent` runs on when its request names none: the agent's own, else the
    /// configuration's; `None` when unknown — no agent list read, an agent it does not name, or a
    /// configuration that named none.
    pub(crate) fn default_for(&self, agent: Option<&str>) -> Option<String> {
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
