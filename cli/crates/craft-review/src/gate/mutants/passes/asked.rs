//! What the worker asks before any mutant runs (realm @nick/craft, node #902): the change's mutants
//! as cargo-mutants lists them, and the workspace's targets as `cargo metadata` gives them — a
//! metadata that does not read leaves each package its whole suite, never ends the run.

use super::super::command;
use super::super::listed::{self, Listed};
use super::super::spawn::{self, Ended};
use super::super::worker::Came;
use super::At;

/// The change's mutants, listed; `Err` what ended the worker.
pub(super) fn list(at: &At<'_>) -> Result<Vec<Listed>, Came> {
    let (program, cmd) = command::list(at.req, at.dir, at.tree);
    let logs = (at.dir.join("list.json"), at.dir.join("list.err"));
    let ended = spawn::run(cmd, &program, (&logs.0, &logs.1), at.clock);
    let err = std::fs::read_to_string(&logs.1).unwrap_or_default();
    let last = super::super::super::check::last_line(&err);
    let broken = |message| Err(Came::Broken { message });
    match ended {
        Ended::Exited(Some(0)) => {
            let text = std::fs::read_to_string(&logs.0).unwrap_or_default();
            if text.trim().is_empty() && !super::super::worker::says_none(&err) {
                return broken(format!(
                    "cargo-mutants listed nothing and did not say the change holds no mutant: {last}"
                ));
            }
            listed::parse(&text).map_err(|message| Came::Broken { message })
        }
        Ended::Exited(_) if err.contains("no such command") => Err(Came::Missing),
        Ended::Exited(code) => broken(format!(
            "cargo-mutants could not list the change's mutants (exit {code:?}): {last}"
        )),
        ended @ (Ended::Missing | Ended::TimedOut(_) | Ended::Stopped | Ended::Broken(_)) => {
            Err(came_of(ended))
        }
    }
}

/// The workspace's metadata, or why it did not read; `Err` what ended the worker.
pub(super) fn metadata(at: &At<'_>) -> Result<Result<String, String>, Came> {
    let (program, cmd) = command::metadata(at.req, at.tree);
    let logs = (at.dir.join("metadata.json"), at.dir.join("metadata.err"));
    match spawn::run(cmd, &program, (&logs.0, &logs.1), at.clock) {
        Ended::Exited(Some(0)) => Ok(std::fs::read_to_string(&logs.0).map_err(|e| e.to_string())),
        Ended::Exited(code) => {
            let err = std::fs::read_to_string(&logs.1).unwrap_or_default();
            let last = super::super::super::check::last_line(&err);
            Ok(Err(format!("cargo metadata exited {code:?}: {last}")))
        }
        Ended::Missing => Ok(Err(format!("{program} is not there"))),
        Ended::Broken(why) => Ok(Err(why)),
        ended @ (Ended::TimedOut(_) | Ended::Stopped) => Err(came_of(ended)),
    }
}

pub(super) fn came_of(ended: Ended) -> Came {
    match ended {
        Ended::Exited(code) => Came::Exited { code },
        Ended::Missing => Came::Missing,
        Ended::TimedOut(secs) => Came::TimedOut { secs },
        Ended::Stopped => Came::Stopped,
        Ended::Broken(message) => Came::Broken { message },
    }
}
