//! What a run's host says of itself once, for every attempt line it writes (realm @nick/craft,
//! node #89): its version, and the model it answers a request that names none with. No host says
//! which model answered, so a later round's shadow knows a lens's model by what was asked of which
//! host; what a host cannot say stays unknown, never guessed.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::HostKind;
use super::host::Host;

/// The host's version and its default model, each `None` when it could not say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) version: Option<String>,
    pub(crate) default_model: Option<String>,
}

/// How long the host is given to say one thing of itself.
const SAY_WITHIN: Duration = Duration::from_secs(20);

/// What `command` printed for `args`, run in `cwd` as the run's tasks are — craft's environment
/// and the plugin root `root`, standalone, never attached to a running server —, when it ran,
/// succeeded and finished within [`SAY_WITHIN`]; a process past it is killed.
fn said(command: &Path, args: &[&str], at: (&Path, &Path)) -> Option<String> {
    said_within(command, args, at, SAY_WITHIN)
}

/// [`said`] within `limit`.
fn said_within(
    command: &Path,
    args: &[&str],
    (cwd, root): (&Path, &Path),
    limit: Duration,
) -> Option<String> {
    let mut child = Command::new(command)
        .args(args)
        .current_dir(cwd)
        .env("CLAUDE_PLUGIN_ROOT", root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        out.read_to_string(&mut text).ok().map(|_| text)
    });
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _killed = child.kill();
            let _reaped = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let text = reader.join().ok()??;
    status.success().then_some(text)
}

/// The identity of `host` as it runs in `repo` under the plugin root `root`, its version `known`
/// as the run read it already — OpenCode's preflight; craft asks Codex and pi for nothing beyond
/// their tasks, so theirs stays unknown and every read of theirs is kept. A delegated OpenCode
/// runs each task in the session that called craft, whose version and model craft cannot ask:
/// both unknown.
pub(crate) fn of(host: &Host, (repo, root): (&Path, &Path), known: Option<String>) -> Identity {
    if host.delegate.is_some() {
        return Identity::default();
    }
    let version = known
        .map(|v| craft_review::plain::line(v.trim()))
        .filter(|v| !v.is_empty());
    let default_model = (host.kind == HostKind::OpenCode)
        .then(|| said(&host.command, &["debug", "config"], (repo, root)))
        .flatten()
        .and_then(|c| opencode_default(&c));
    Identity {
        version,
        default_model,
    }
}

impl Identity {
    /// The one note of a run whose OpenCode, asked, could not say what reads are judged by: every
    /// read of it is kept by the shadow; `None` when it said all, or was asked nothing.
    pub(crate) fn note(&self, host: &Host) -> Option<String> {
        let asked = host.kind == HostKind::OpenCode && host.delegate.is_none();
        let unsaid = self.version.is_none() || self.default_model.is_none();
        (asked && unsaid).then(|| {
            "the host did not say its version or default model: the shadow of narrowing keeps every read of this run".to_owned()
        })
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
