//! What the store writer (`craft_store::answer`) is handed for a checkpoint or the record, and what
//! it answers — the request the JavaScript adapter read before it (now `integrations/shared/binary-filing-replay.mjs`, test infrastructure) (its `common`, `checkpoint` and
//! `finalize`) — and the writer that carries them.

use serde::{Deserialize, Serialize};
use std::path::Path;

use serde_json::Value;

use super::{Filing, Told};

/// The fields both writes carry.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Common<'a> {
    pub(super) repo: &'a str,
    pub(super) craft_version: &'a str,
    pub(super) session: &'a str,
    pub(super) dir: &'a str,
    pub(super) rejoin: bool,
    pub(super) steps: &'a [Told],
    pub(super) head: &'a str,
    /// The run's identity as it ran ([`super::Ctx`]), which the adapter files under when the
    /// working copy `repo` is gone.
    pub(super) git_dir: &'a str,
    pub(super) branch: Option<&'a str>,
    pub(super) dirty: bool,
    /// The host the run's tasks ran in; empty, the adapter's default.
    pub(super) runtime: &'a str,
}

impl<'a> Common<'a> {
    pub(super) fn of(filing: &'a Filing, rejoin: bool) -> Self {
        Self {
            repo: &filing.ctx.repo,
            craft_version: &filing.ctx.craft_version,
            session: &filing.session,
            dir: &filing.run_dir,
            rejoin,
            steps: &filing.steps,
            head: &filing.ctx.head,
            git_dir: &filing.ctx.git_dir,
            branch: filing.ctx.branch.as_deref(),
            dirty: filing.ctx.dirty,
            runtime: &filing.ctx.runtime,
        }
    }
}

/// A checkpoint as the adapter takes it: the start's, or the one of the phase the steps ended.
#[derive(Serialize)]
pub(super) struct CheckpointAsked<'a> {
    #[serde(flatten)]
    pub(super) common: Common<'a>,
    pub(super) start: bool,
}

/// What the adapter answered a checkpoint.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct CheckpointDone {
    pub(super) skipped: bool,
    pub(super) phase: String,
    pub(super) run_dir: String,
    pub(super) error: String,
}

/// The record as the adapter takes it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RecordAsked<'a> {
    #[serde(flatten)]
    pub(super) common: Common<'a>,
    pub(super) step: &'a Value,
    pub(super) retry: bool,
    pub(super) depth: &'a str,
    pub(super) strict: bool,
    pub(super) via: &'a str,
    pub(super) output_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) output_tokens_scope: Option<&'a str>,
    /// What a stopped segment's record files ([`super::Filing::identity`]); none — every other
    /// record —, left out.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub(super) identity: &'a str,
}

/// What a finished run's publication after the fact amends in its filed record.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PublicationAsked<'a> {
    #[serde(flatten)]
    pub(super) common: Common<'a>,
    pub(super) step: &'a Value,
    pub(super) record_file: &'a str,
}

/// What the adapter answered the record: whether it landed, and the logger's warning or failure.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct RecordDone {
    pub(super) ok: bool,
    pub(super) reason: String,
    /// The record file the store holds, as craft-log-run named it (`wrote` or `already filed`).
    pub(super) file: String,
    /// The store found the record its identity names filed already: nothing was filed now.
    pub(super) already: bool,
}

/// One write as the adapter is asked for it.
#[derive(Debug, Clone, Copy)]
pub struct Call<'a> {
    pub run: &'a Path,
    /// craft's plugin root, whose commit the record is stamped with; `""` when the run knows none.
    pub root: &'a str,
    /// `checkpoint`, `finalize`, `record` (a record filed as its run built it) or `publication`.
    pub command: &'a str,
    pub request: &'a Value,
}

/// Why a write did not come back with an answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WriteError {
    #[error(
        "neither HOME nor the passwd entry names a home, so there is no run store (~/.craft/runs)"
    )]
    NoStore,
    #[error("the record writer could not run: {0}")]
    Broken(String),
    #[error("the run store refused the write: {0}")]
    Store(String),
    #[error("the record writer gave no answer: {0}")]
    NoAnswer(String),
}

/// Runs a write: the real one writes the store itself ([`super::StoreWriter`]).
pub trait Writer {
    /// The JSON object the adapter answered.
    ///
    /// # Errors
    /// When it could not be run or printed no answer.
    fn write(&self, call: &Call<'_>) -> Result<Value, WriteError>;
}
