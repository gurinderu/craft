//! The fence `craft <kind> recover` sets on a run it ended stopped (`<run>/host-recovered-stop`):
//! the run's lock excludes only a submit already holding it, so a submit of the lost step that
//! takes the lock after the recovery let it go would go on past the stop and file a finished
//! record beside its INCOMPLETE one. The fence names where the run stood when it was recovered —
//! its state as last saved: the stop that state is at, as the stop's INCOMPLETE record is
//! identified ([`craft_store::identity::stop_identity`]), and when it was written; every committed
//! step of any kind saves the state anew, so even one that leaves its content as it was moves
//! the run on. Every submit the Claude Code driver runs checks the fence under that lock: a plain
//! one is refused while the run still stands there, and a `--resume` — which opens a new segment,
//! as the stop's answer tells — goes on and lifts it once its step committed. A run that has moved
//! on since — a resume whose lift did not happen, a host driver of the binary's own
//! (`craft <kind> run`) that never reads the fence — is past that stop: the fence is stale, shed
//! by the next plain submit that commits, which goes on.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use craft_step::claude::lock::Held;
use craft_store::identity::{run_identity, stop_identity};
use serde_json::{Value, json};

/// `<run>/host-recovered-stop`.
fn file(run: &Path) -> PathBuf {
    run.join("host-recovered-stop")
}

/// Where the run in `run` stands: the stop its state is at and when that state was written (in
/// nanoseconds since the epoch, where the file system keeps it); null when it holds no state to
/// read.
fn standing(run: &Path) -> Value {
    let path = run.join("state.json");
    let Ok(state) = std::fs::read(&path) else {
        return Value::Null;
    };
    let written = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos().to_string());
    json!({"stop": stop_identity(&run_identity("", run), &state), "written": written})
}

/// The fence on `run`, as it stands.
enum Fence {
    None,
    /// Where the run stood when it was set ([`standing`]).
    At(Value),
    /// A fence that cannot be read, or is not one this binary wrote: it guards the run whatever.
    Unread,
}

fn fence(run: &Path) -> Fence {
    match std::fs::read_to_string(file(run)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Fence::None,
        Err(_) => Fence::Unread,
        Ok(text) => serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.get("at").cloned())
            .map_or(Fence::Unread, Fence::At),
    }
}

/// Sets the fence on `run` where its state stands now, under its lock (`_held`).
///
/// # Errors
/// When its file cannot be written.
pub(crate) fn mark(_held: &Held, run: &Path) -> Result<()> {
    let path = file(run);
    let text = json!({"at": standing(run), "resume": "go on with --resume"});
    std::fs::write(&path, format!("{text}\n"))
        .with_context(|| format!("writing {}", path.display()))
}

/// Refuses a plain submit of `kind` on a `run` fenced where it still stands, under its lock
/// (`_held`); one on a run that has moved past its fence goes on, and its [`lift`] once its step
/// committed sheds the stale fence.
///
/// # Errors
/// When the run is fenced where it stands and the submit is no `resume`.
pub(crate) fn check(_held: &Held, run: &Path, kind: &str, resume: bool) -> Result<()> {
    if resume {
        return Ok(());
    }
    match fence(run) {
        Fence::At(at) if at == standing(run) => {}
        Fence::Unread => {}
        Fence::None | Fence::At(_) => return Ok(()),
    }
    let d = run.display().to_string().replace('\'', r"'\''");
    anyhow::bail!(
        "the run in {} was recovered as stopped after its driver lost a step: a plain submit would go on past that stop, so nothing was taken; continue it with `craft {kind} submit --run '{d}' --resume`",
        run.display()
    )
}

/// Lifts the fence on `run` once a submit committed — a `--resume`, or a plain one on a run moved
/// past its fence —, under its lock (`_held`): what to say when it cannot be lifted, never this
/// one's step; `None` when it is gone or there was none. One left in place refuses no plain submit
/// once the run has moved on from where it stood.
pub(crate) fn lift(_held: &Held, run: &Path) -> Option<String> {
    match std::fs::remove_file(file(run)) {
        Ok(()) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!(
            "the run's stop fence was not lifted ({e}): it refuses a plain submit until the run moves on, so resume it again with --resume"
        )),
    }
}

#[cfg(test)]
mod tests;
