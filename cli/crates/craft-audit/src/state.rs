//! An audit run's state between steps, kept in `state.json` in its run directory: its arguments,
//! what its scout found, the pass it is in, and every task it handed out with what its answer
//! said. The findings, what was read and the verdict are derived from the tasks at each step.

use std::path::{Path, PathBuf};

use craft_review::gate::Gate;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::kind::AuditKind;
use crate::scout::Scouted;

mod args;

pub use args::{Args, Recording};

/// The state file's format: 2 holds the mechanical gate (realm @nick/craft, node #759), 3 the
/// dimensions and their tasks (node #774), 4 the decision memory and its judge handoffs. An older
/// format reads without what came after it: 1 without a gate, 1–2 without dimensions, 1–3 without
/// memory. A resume adds none of these. Any other version is refused, not misread.
pub const STATE_VERSION: u32 = 4;

/// The formats this binary reads.
const READS: std::ops::RangeInclusive<u32> = 1..=STATE_VERSION;

/// One task of an audit run ([`craft_step::Task`]).
pub type Task = craft_step::Task<AuditKind>;

/// Why a run's state could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("reading the audit state {}", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("parsing the audit state {}", path.display())]
    Malformed {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error(
        "the audit state {} is of format {found}; this craft reads formats 1 to {STATE_VERSION} only: start a new audit",
        path.display()
    )]
    Version { path: PathBuf, found: u32 },
    #[error(transparent)]
    Encode(#[from] serde_json::Error),
    #[error("writing {}", path.display())]
    Unwritable {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Where a run stands: the agents it waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Lens,
    Verify,
    Match,
    Rule,
    Done,
}

/// An audit run between steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditState {
    pub version: u32,
    /// The repository root it audits.
    pub cwd: PathBuf,
    pub args: Args,
    pub scout: Scouted,
    /// The mechanical gate its start ran once over the whole scope, before any lens (realm
    /// @nick/craft, node #759); a state written before it reads as a run whose profiles had none.
    #[serde(default, skip_serializing_if = "no_gate")]
    pub gate: Gate,
    /// The gate's tool findings, each its profile's, pooled before every lens's; none when the
    /// gate was red, as no lens reads them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seeds: Vec<Value>,
    /// A stop cut the gate short ([`craft_review::gate::GateSetup::cancel`]): no lens ran over it,
    /// and no resume goes on with the run, which would never run the gate again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gate_cut: bool,
    /// The language-independent dimensions (realm @nick/craft, node #774); none in a state written
    /// before them, whose run has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<crate::dimensions::Dimensions>,
    /// Decision memory (format 4); older runs continue without adding a recall or judges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<crate::memory::AuditMemory>,
    pub phase: Phase,
    /// The pass it is in: the first reads what the budget buys, each resume of a finished run
    /// reads what the passes before left unread.
    pub pass: u32,
    /// Every task handed out, in order.
    pub tasks: Vec<Task>,
    /// How the host ran tasks weaker than asked, each note once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub degraded: Vec<String>,
    /// What the run noted of its own handling: a refused answer file it could not move aside.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Why the run stopped before its end, its pending tasks held for a resume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<craft_step::stop::Stop>,
    /// The stop `craft <kind> recover` ended the run on ([`craft_step::recovered`]): a plain
    /// submit is refused while it stands, and the next step that moves the run clears it. Its
    /// forms need no new format version ([`craft_step::recovered::Recovered`]).
    #[serde(default, skip_serializing_if = "craft_step::recovered::unset")]
    pub recovered_stop: Option<craft_step::recovered::Recovered>,
}

/// Whether `gate` is none at all: no profile of the run had one and none was turned off.
fn no_gate(gate: &Gate) -> bool {
    *gate == Gate::default()
}

/// A state's format, read before its shape.
#[derive(Deserialize)]
struct Format {
    version: u32,
}

/// Where a run's state is kept.
#[must_use]
pub fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

/// The run's state in `dir`.
///
/// # Errors
/// When it cannot be read, is not a state, or another format wrote it.
pub fn load(dir: &Path) -> Result<AuditState, StateError> {
    let path = state_path(dir);
    let text = std::fs::read_to_string(&path).map_err(|source| StateError::Unreadable {
        path: path.clone(),
        source,
    })?;
    let malformed = |source| StateError::Malformed {
        path: path.clone(),
        source,
    };
    let found = serde_json::from_str::<Format>(&text)
        .map_err(malformed)?
        .version;
    if !READS.contains(&found) {
        return Err(StateError::Version { path, found });
    }
    serde_json::from_str(&text).map_err(malformed)
}

/// Writes the run's state into `dir`, whole or not at all.
///
/// # Errors
/// When it cannot be encoded or written.
pub fn save(dir: &Path, state: &AuditState) -> Result<(), StateError> {
    let path = state_path(dir);
    let tmp = dir.join("state.json.tmp");
    let text = format!("{}\n", serde_json::to_string_pretty(state)?);
    std::fs::write(&tmp, text).map_err(|source| StateError::Unwritable {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, &path).map_err(|source| StateError::Unwritable { path, source })
}

#[cfg(test)]
mod tests;
