//! How a run is resumed by what drives it (realm @nick/craft, nodes #855, #856): the step
//! protocol's own command, `craft <kind> submit --run <dir> --resume`, hands the tasks out again to
//! a driver that runs them; a run the binary drives itself (`craft <kind> run --backend <host>`) is
//! resumed by that command again, with the flags its resume does not read back from the run.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A run the binary drives itself: its host, each flag its resume is given again with its value,
/// and each switch given bare — none for a run a host's own tool drives (`--delegate`), which
/// gives its own. The switches are a field of their own, so a binary that knows none reads a
/// state naming one and prints a line it can run, without them (realm @nick/craft, node #923).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Driven {
    pub backend: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub switches: Vec<String>,
}

/// The flag the host binary a run's tasks run is given by.
pub const HOST_BIN: &str = "--host-bin";

/// The host binary `given` as a resume runs it from any directory: a path made absolute where the
/// run's tasks start it — in `repo` on Unix, where the host is started inside the repository;
/// against this directory on Windows, which resolves a program before the child's directory — and
/// a bare name kept for the PATH, which is how it was found.
fn resolved(given: &Path, repo: &Path) -> PathBuf {
    if given.components().count() <= 1 {
        given.to_owned()
    } else if cfg!(windows) {
        std::path::absolute(given).unwrap_or_else(|_| given.to_owned())
    } else {
        repo.join(given)
    }
}

/// `text` as one word for sh: single-quoted, each single quote within closed, escaped and opened.
pub(super) fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// A word of the command read back from the run's state — the backend, a flag's name — as it is
/// when it holds only what a backend or a flag is spelled with, else quoted, so a state edited by
/// hand never prints a command that runs more than craft.
fn word(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if plain { text.to_owned() } else { quoted(text) }
}

impl Driven {
    /// This command with its host binary ([`HOST_BIN`]) as the run's tasks find it when they start
    /// in `repo`, so its resume runs that binary from any directory; a path resolved already, and a
    /// bare name, stay as they are (realm @nick/craft, node #856).
    #[must_use]
    pub fn rooted(mut self, repo: &Path) -> Self {
        for (flag, value) in &mut self.flags {
            if flag == HOST_BIN {
                *value = resolved(Path::new(value), repo).display().to_string();
            }
        }
        self
    }

    /// The command that resumes the run of `kind` in `dir`.
    #[must_use]
    pub fn command(&self, kind: &str, dir: &Path) -> String {
        let mut line = format!(
            "craft {kind} run --backend {} --run {}",
            word(&self.backend),
            quoted(&dir.display().to_string())
        );
        for (flag, value) in &self.flags {
            line.push_str(&format!(" {} {}", word(flag), quoted(value)));
        }
        for switch in &self.switches {
            line.push_str(&format!(" {}", word(switch)));
        }
        line
    }
}

/// The command that resumes the run of `kind` in `dir`: the one that drives it when the binary
/// does, else the step protocol's.
#[must_use]
pub fn resume_of(kind: &str, dir: &Path, driven: Option<&Driven>) -> String {
    driven.map_or_else(|| super::resume(kind, dir), |d| d.command(kind, dir))
}

/// What a resume of a run the binary drives tells it before going on (realm @nick/craft, nodes
/// #856, #947): the command that drives it now, the plugin root its tasks run in when its kind
/// keeps that beside the command, and why that is not the one its start saved. The kind's step
/// applies it in the save that commits the step, so a resume that takes nothing, or another
/// process held the run from, leaves the run's resume line — and the stop a record names — as
/// it stood.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Told {
    pub driven: Driven,
    pub craft_root: Option<String>,
    pub note: Option<String>,
}
