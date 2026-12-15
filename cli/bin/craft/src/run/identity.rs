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

/// What OpenCode 2.x is asked its configuration by, on a private server of its own.
const STANDALONE_CONFIG: [&str; 3] = ["--standalone", "debug", "config"];

/// How long the host is given to say one thing of itself: a private server takes some seconds to
/// start (about 4 on 2.5.1, observed).
const SAY_WITHIN: Duration = Duration::from_secs(30);

/// What `command` printed for `args`, run in `cwd` with craft's environment and the plugin root
/// `root`, as the run's tasks are, when it ran, succeeded and finished within [`SAY_WITHIN`]; a
/// process past it is killed.
fn said(command: &Path, args: &[&str], at: (&Path, &Path)) -> Option<String> {
    said_within(command, args, at, SAY_WITHIN)
}

/// [`said`] within `limit`. The command runs in a process group of its own: OpenCode
/// `--standalone` starts a private server, and an installation that wraps its binary in another
/// process (npm's) leaves the client a grandchild; past the limit the whole group is killed, and a
/// member still holding the output once the command exited is killed too, so nothing it started
/// outlives the ask.
fn said_within(
    command: &Path,
    args: &[&str],
    (cwd, root): (&Path, &Path),
    limit: Duration,
) -> Option<String> {
    let mut cmd = Command::new(command);
    cmd.args(args)
        .current_dir(cwd)
        .env("CLAUDE_PLUGIN_ROOT", root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    isolate(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    let mut out = child.stdout.take()?;
    let (send, read) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _gone = send.send(out.read_to_string(&mut text).ok().map(|_| text));
    });
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            // Past the limit, or not to be waited on: the group, its leader not yet reaped.
            Ok(None) | Err(_) => {
                kill_group(&mut child);
                let _reaped = child.wait();
                return None;
            }
        }
    };
    let left = deadline.saturating_duration_since(Instant::now());
    if let Ok(text) = read.recv_timeout(left.max(Duration::from_millis(200))) {
        return text.filter(|_| status.success());
    }
    // A member of the group still holds the output, which pins the group's id: killed.
    kill_group(&mut child);
    None
}

/// Puts the command in a process group of its own.
#[cfg(unix)]
fn isolate(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

#[cfg(not(unix))]
fn isolate(_cmd: &mut Command) {}

/// Kills `child`'s process group, every process it started with it.
#[cfg(unix)]
fn kill_group(child: &mut std::process::Child) {
    use nix::sys::signal::{Signal, killpg};
    use nix::unistd::Pid;
    match i32::try_from(child.id()) {
        Ok(pid) => {
            let _gone = killpg(Pid::from_raw(pid), Signal::SIGKILL);
        }
        Err(_) => {
            let _killed = child.kill();
        }
    }
}

#[cfg(not(unix))]
fn kill_group(child: &mut std::process::Child) {
    let _killed = child.kill();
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
    // On a private server of its own (`--standalone`, 2.x): never the user's background service,
    // which a plain `opencode debug config` connects to (observed on 2.5.1). A 1.x OpenCode, which
    // has no such flag, is asked nothing.
    let two = version
        .as_deref()
        .and_then(super::opencode::major_of)
        .is_some_and(|m| m >= 2);
    let default_model = (host.kind == HostKind::OpenCode && two)
        .then(|| said(&host.command, &STANDALONE_CONFIG, (repo, root)))
        .flatten()
        .and_then(|c| opencode_default(&c));
    Identity {
        version,
        default_model,
    }
}

impl Identity {
    /// The version a run read already, nothing asked yet.
    pub(crate) fn known(version: Option<String>) -> Self {
        Self {
            version,
            default_model: None,
        }
    }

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
