//! The audit's dimensions (realm @nick/craft, node #774): each one agent over the whole audited
//! scope, not over a batch — the language-independent `architecture`, `dead-code`, `duplication`
//! and `test-health`, and, when the scout found Rust, the Rust ones the `rust-audit` workflow runs
//! ([`rust`]). They run after the gate beside the lens agents, outside the lens-agent budget, and
//! not at all over a red gate. Each answers as a lens does with what it read and ran beside
//! (`evidence`); its findings join the pool and are verified from Medium up as a lens's are, an
//! unused-crates candidate at any severity. The binary gives three of them what the code graph says
//! of the whole project ([`graph`]); one that did not run — no answer with evidence, said it could
//! not run (a tool it needs missing), or its agent died — is NOT RUN with its reason, holds an
//! Approve at Warning, and a resume buys it again ([`said`]).

use std::collections::BTreeMap;
use std::path::PathBuf;

use craft_review::agent::AgentKind;
use craft_review::cancel::Cancel;
use craft_step::Model;
use serde::{Deserialize, Serialize};

mod catalog;
pub mod facts;
pub mod graph;
pub mod rust;
pub mod said;

pub use catalog::{Dim, GENERAL, RUST, UNUSED_CRATES, spec};
pub use said::{Said, Status, said};

/// The dimensions the code graph has a part for.
pub const GRAPHED: [&str; 3] = ["architecture", "dead-code", "test-health"];

/// How a start reads the code graph for its dimensions: the reviewer's profiles that may record
/// one, the program asked when none does (`codebase-memory-mcp`; empty, none), and the stop.
#[derive(Debug, Clone, Default)]
pub struct DimensionSetup {
    pub projects: Option<PathBuf>,
    pub probe: String,
    pub cancel: Cancel,
}

/// A dimension of a language present that the project does not need, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unneeded {
    pub name: String,
    pub why: String,
}

/// The dimensions of a run, kept in its state; a state written before them holds none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Dimensions {
    /// The dimensions the run hands out, in order.
    pub selected: Vec<String>,
    /// Those of a language present the project does not need.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unneeded: Vec<Unneeded>,
    /// Turned off at the start (`--no-dimensions`): none runs, each named skipped.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
    /// Why the code graph gave them nothing at all; "" when it was read or not needed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub graph_skipped: String,
    /// What the graph says to each dimension it has a part for, by name, bounded.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub graph: BTreeMap<String, String>,
    /// What the binary found for a Rust dimension (the files holding `unsafe`, the published
    /// libraries), by name, bounded.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub facts: BTreeMap<String, String>,
}

impl Dimensions {
    /// The dimensions of a start told to run none, before it knew which it would have run.
    #[must_use]
    pub fn off() -> Self {
        Self {
            skipped: true,
            ..Self::default()
        }
    }
}

/// The agent and model of dimension `name`'s task: its catalogue's, Opus on the host's task agent
/// for a name it lacks.
#[must_use]
pub fn runs_on(name: &str) -> (Model, Option<AgentKind>) {
    spec(name).map_or((Model::Opus, None), |d| (d.model, d.agent))
}
