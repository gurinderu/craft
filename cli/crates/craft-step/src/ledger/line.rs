//! The ledger's lines ([`super`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Tokens a process spent, as its host counted them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    /// Every token, cached ones included.
    pub total: u64,
}

/// One line of the ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Line {
    Launched(Launched),
    Attempt(Attempt),
    Settled(Settled),
    Verified(Verified),
}

/// One process a host driver is about to start for a task.
///
/// Written before the process is spawned so a hard stop or a lost completion append leaves the
/// attempt identifiable as an unknown spend (realm @nick/craft, node #954).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Launched {
    /// Unique across processes and restarts; matched by the completing [`Attempt::attempt_id`].
    pub attempt_id: String,
    pub id: String,
    pub label: String,
    /// The host that ran it: `opencode`, `opencode-delegated`, `codex`, `pi`, `agy`.
    pub backend: String,
    /// The tier the binary asked for (`opus`, `sonnet`, `haiku`).
    pub tier: String,
    /// The model the request named; `None`, the host's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default)]
    pub at_ms: Option<u64>,
}

/// One process a host ran for a task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    /// Matches the [`Launched::attempt_id`] written before this process started; `None` on ledgers
    /// written before launch markers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    pub id: String,
    pub label: String,
    /// The host that ran it: `opencode`, `codex`, `pi`.
    pub backend: String,
    /// The tier the binary asked for (`opus`, `sonnet`, `haiku`).
    pub tier: String,
    /// The model the request named; `None`, the host's default.
    #[serde(default)]
    pub model: Option<String>,
    /// The host's version, as it said it once for the run; `None` when it said none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_version: Option<String>,
    /// The host's default model, as it said it once for the run, when the request named none
    /// (`model` `None`); `None` when it cannot say or the request named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    /// The host's agent the process ran on; `None` for a host that names none, or unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// Where its prompt's body came from: `own` (craft's own agent on the host), `claude-code:<agent>`
    /// (that Claude Code agent's body in the message), `bare` (none); `None` when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// The models the host said answered; empty, it said none.
    #[serde(default)]
    pub models: Vec<String>,
    /// `None`: the host said no spend — unknown, not zero.
    #[serde(default)]
    pub tokens: Option<Tokens>,
    #[serde(default)]
    pub cost_usd: Option<f64>,
    /// How the process came back, as the host driver reads it; `refused`, refused for its
    /// request rate and asked again.
    pub got: String,
    #[serde(default)]
    pub at_ms: Option<u64>,
}

/// How a task left the pending set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// Answered on its first ask.
    Answered,
    /// Answered after it was asked again.
    Retried,
    /// Failed with its retries spent, or as it said it could not look.
    Died,
    /// Abandoned by its host at its deadline.
    Abandoned,
}

/// The size of what a task was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Size {
    /// The changed files it was given as its own.
    pub files: u64,
    /// Their changed lines, added and removed; `None` when git could not count them.
    #[serde(default)]
    pub lines: Option<u64>,
}

/// The findings an answer raised.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Raised {
    pub by_severity: BTreeMap<String, u64>,
    /// Each finding's key, as the kind keys its findings, for joining its verification.
    pub keys: Vec<String>,
}

/// A task as it left the pending set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settled {
    pub id: String,
    pub label: String,
    /// What it was for: its kind's tag as `kind` and the kind's own fields (a review lens's
    /// `profile`, `lens`, `round`, `slice`).
    pub task: Value,
    pub tier: String,
    pub outcome: Outcome,
    pub retries: u32,
    pub prompt_bytes: u64,
    #[serde(default)]
    pub size: Option<Size>,
    /// `None`: its answer carries no findings list (or there is no answer).
    #[serde(default)]
    pub findings: Option<Raised>,
    #[serde(default)]
    pub at_ms: Option<u64>,
}

/// The tier each finding of a finished run settled at, by its key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verified {
    pub tiers: BTreeMap<String, String>,
    #[serde(default)]
    pub at_ms: Option<u64>,
}
