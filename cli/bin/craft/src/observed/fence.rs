//! The fence `craft <kind> recover` sets on a run it ended stopped (`<run>/host-recovered-stop`):
//! the run's lock excludes only a submit already holding it, so a submit of the lost step that
//! takes the lock after the recovery let it go would go on past the stop and file a finished
//! record beside its INCOMPLETE one. Every submit the Claude Code driver runs checks the fence under
//! that lock: a plain one is refused, and a `--resume` — which opens a new segment, as the stop's
//! answer tells — goes on and lifts it once its step committed.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use craft_step::claude::lock::Held;

/// `<run>/host-recovered-stop`.
fn file(run: &Path) -> PathBuf {
    run.join("host-recovered-stop")
}

/// Sets the fence on `run`, under its lock (`_held`).
///
/// # Errors
/// When its file cannot be written.
pub(crate) fn mark(_held: &Held, run: &Path) -> Result<()> {
    let path = file(run);
    std::fs::write(&path, "recovered stopped: go on with --resume\n")
        .with_context(|| format!("writing {}", path.display()))
}

/// Refuses a plain submit of `kind` on a fenced `run`, under its lock (`_held`).
///
/// # Errors
/// When the run is fenced and the submit is no `resume`.
pub(crate) fn check(_held: &Held, run: &Path, kind: &str, resume: bool) -> Result<()> {
    if resume || !file(run).exists() {
        return Ok(());
    }
    let d = run.display().to_string().replace('\'', r"'\''");
    anyhow::bail!(
        "the run in {} was recovered as stopped after its driver lost a step, and its INCOMPLETE record is filed: a plain submit would go on past that stop, so nothing was taken; continue it with `craft {kind} submit --run '{d}' --resume`",
        run.display()
    )
}

/// Lifts the fence on `run` after a `--resume` committed, under its lock (`_held`); a fence that
/// cannot be lifted is said on stderr and refuses the next plain submit, never this one's step.
pub(crate) fn lift(_held: &Held, run: &Path) {
    match std::fs::remove_file(file(run)) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            let _unheard = writeln!(
                std::io::stderr().lock(),
                "craft: the run's stop fence was not lifted ({e}): resume it again with --resume"
            );
        }
    }
}

#[cfg(test)]
mod tests;
