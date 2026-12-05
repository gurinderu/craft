//! What an audit is run with, kept in its state.

use serde::{Deserialize, Serialize};

/// What the binary files the run's record with: the craft plugin root its `craftCommit` is read
/// off ("" none), the host session it names ("" none) and the run's identity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Recording {
    pub root: String,
    pub session: String,
    /// The run's identity, kept from its start: what its record files under, so a filing of it
    /// again finds the record already filed (`craft_store::identity`); "" in a run started before
    /// runs kept one, which its resolved directory names instead. That name finds only a record a
    /// binary keeping identities filed under it, never one an older binary filed with no
    /// `filingId`: such a run, refiled past its proof's hour, can file a second record (accepted,
    /// realm @nick/craft, node #843).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
}

/// What an audit is run with.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Args {
    /// The paths under the repository root it reads; none, the whole project.
    pub paths: Vec<String>,
    /// The bytes of whole files one lens agent reads at most, a larger file alone.
    pub batch_bytes: u64,
    /// The lens agents one pass buys at most; `None`, one of each lens over each batch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lens_agents: Option<usize>,
    /// The craft release that runs it, for its record and the rubric paths its prompts name.
    pub craft_version: String,
    /// The craft plugin root its prompts find the skills under.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft_root: Option<String>,
    /// Where the binary files its record (`start --record`); none, and nothing is filed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<Recording>,
    /// The host that started it natively (`craft audit run`): its record's `runtime`; none, and
    /// the record names `claude-code`, as a state written before it did (realm @nick/craft,
    /// node #513).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
    /// The command that drives it when the binary does (`craft audit run`), which its resume lines
    /// name; none, the step protocol's own (realm @nick/craft, node #856).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub driven: Option<craft_step::stop::Driven>,
    /// The launcher's records, read once before starting; an unreadable list is named, not fatal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prior_decisions: Option<Result<serde_json::Value, String>>,
    /// Apply only the launcher's records, without a recall of our own.
    pub no_recall: bool,
    /// Why the launcher's recall was incomplete; meaningful only with `no_recall`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recall_degraded: Option<String>,
}

impl Args {
    /// The command that resumes the audit in `dir`, as what drives it resumes it.
    #[must_use]
    pub fn resume(&self, dir: &std::path::Path) -> String {
        craft_step::stop::resume_of("audit", dir, self.driven.as_ref())
    }
}
