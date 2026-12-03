//! How a run is resumed by what drives it (realm @nick/craft, nodes #855, #856): the step
//! protocol's own command, `craft <kind> submit --run <dir> --resume`, hands the tasks out again to
//! a driver that runs them; a run the binary drives itself (`craft <kind> run --backend <host>`) is
//! resumed by that command again, with the flags its resume does not read back from the run.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// A run the binary drives itself: its host, and each flag its resume is given again, with its
/// value — none for a run a host's own tool drives (`--delegate`), which gives its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Driven {
    pub backend: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<(String, String)>,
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
        line
    }
}

/// The command that resumes the run of `kind` in `dir`: the one that drives it when the binary
/// does, else the step protocol's.
#[must_use]
pub fn resume_of(kind: &str, dir: &Path, driven: Option<&Driven>) -> String {
    driven.map_or_else(|| super::resume(kind, dir), |d| d.command(kind, dir))
}
