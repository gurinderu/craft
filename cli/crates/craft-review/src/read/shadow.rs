//! The shadow of narrowing (realm @nick/craft, node #89): what a round chained onto a prior one
//! would have skipped had it read only what that round did not read completely — measured, never
//! acted on: every lens still runs. What holds the whole round full is said at its start ([`begin`]);
//! the lens reads it would have skipped are judged once it is done ([`judge`]), from its own reads
//! against the prior round's, and priced from its task ledger ([`saving`]). A read repeats one only
//! under the same instructions: the lens's brief as its sources give it — craft's content and
//! version, the profile, strict mode, the change's spec, the repository rules by their files'
//! blobs ([`crate::read::brief_digest`]). The re-review framing is left out, as it frames the same
//! read rather than asking another, and so is the scout's model-written text — its intent, hot
//! files and wording of the rules — which a run writes afresh each time and which would otherwise
//! keep every read of every round. A round after fix
//! commits keeps every read: narrowing by the callers of what they changed comes with narrowing a
//! scheduled full rescan (`fullEvery`), if ever.

use serde::{Deserialize, Serialize};

use super::Read;

mod judge;
mod memory;
mod said;
mod saving;
mod start;
#[cfg(test)]
mod tests;
mod zone;

pub use judge::judge;
pub use said::{section, step_field};
pub use start::{Start, begin, of_chain};

/// The prior round a shadow compares with: its round, its head and what it read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PriorRead {
    pub round: u32,
    pub head: String,
    /// `None`: the round filed no read (an earlier craft).
    pub read: Option<Read>,
}

/// The lens read of one task a narrowing round would have skipped: the files of `profile`'s part,
/// read completely by `round` at `head`, and why.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pair {
    pub profile: String,
    pub lens: String,
    /// This round's task that read them again.
    pub task: String,
    pub files: Vec<String>,
    pub round: u32,
    pub head: String,
    pub reason: String,
}

/// What the finished round would have skipped, the reads it would have kept by why, and the
/// saving estimated from its task ledger.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Found {
    pub pairs: Vec<Pair>,
    /// Each file read a narrowing round would still run, counted by why.
    pub kept: std::collections::BTreeMap<String, u64>,
    /// The dollars the skipped reads cost this round; `None`, unknown — never zero for unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saving_usd: Option<f64>,
    /// Why the saving is unknown; empty when estimated or when nothing would narrow.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub saving_unknown: String,
    /// Some lens of the round read less than its range already ([`crate::narrow`]; realm
    /// @nick/craft, node #1058).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub narrowed: bool,
}

/// A run's shadow: the prior round it compares with, why nothing narrows when something holds the
/// whole round full, the files changed since the prior head, and once done what it found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shadow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prior: Option<PriorRead>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub delta: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found: Option<Found>,
}

impl Shadow {
    /// Whether the run chains onto no prior round: no shadow to keep or say.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.prior.is_none()
    }
}
