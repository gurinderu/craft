//! `--host-bin` as the resume a run saves names it: resolved where the run's tasks start the host,
//! so the saved line runs the binary they ran from any directory (realm @nick/craft, node #856).

use std::path::{Path, PathBuf};

use craft_step::stop::Driven;
use serde_json::Value;

/// The flag [`Driven`] carries the host binary in.
const FLAG: &str = "--host-bin";

/// `given` as a resume runs it from any directory: a path made absolute where the run's tasks
/// start it — in `repo` on Unix, where the host is started inside the repository; against this
/// directory on Windows, which resolves a program before the child's directory — and a bare name
/// kept for the PATH, which is how it was found.
pub(super) fn resolved(given: &Path, repo: &Path) -> PathBuf {
    if given.components().count() <= 1 {
        given.to_owned()
    } else if cfg!(windows) {
        std::path::absolute(given).unwrap_or_else(|_| given.to_owned())
    } else {
        repo.join(given)
    }
}

/// `driven` with the host binary `given` resolved in `repo` instead; `None` when that changes
/// nothing — no binary given, none in its flags (a delegated run's), or one already resolved there.
fn moved(driven: &Driven, given: Option<&Path>, repo: &Path) -> Option<Driven> {
    let value = resolved(given?, repo).display().to_string();
    let mut moved = driven.clone();
    let (_, saved) = moved.flags.iter_mut().find(|(flag, _)| flag == FLAG)?;
    if *saved == value {
        return None;
    }
    *saved = value;
    Some(moved)
}

/// The start of a review whose tasks start in another repository than the one `driven` resolved
/// the host binary `given` in — craft's own worktree of the pull request `--pr` names, which only
/// the start `step` lays — its run's state told the command that resolves it there, as a resume
/// started from that worktree would be. `Ok(None)` when nothing moved; `Err` why the state could
/// not be told, which then names the command resolved where craft started.
pub(super) fn rehomed(
    step: &Value,
    driven: Option<&Driven>,
    given: Option<&Path>,
) -> Result<Option<Driven>, String> {
    let text = |key| step.get(key).and_then(Value::as_str).map(Path::new);
    let (Some(driven), Some(repo), Some(run)) = (driven, text("repo"), text("run")) else {
        return Ok(None);
    };
    let Some(moved) = moved(driven, given, repo) else {
        return Ok(None);
    };
    let mut state = craft_review::state::load(run).map_err(|e| e.to_string())?;
    state.driven = Some(moved.clone());
    craft_review::state::save(run, &state).map_err(|e| e.to_string())?;
    Ok(Some(moved))
}

#[cfg(test)]
#[path = "host_bin_tests.rs"]
pub(super) mod tests;
