//! The single JSON object `claude -p --output-format json` prints. Observed on claude 2.1.319:
//! the final text in `result`, the shaped answer in `structured_output` under `--json-schema`, a
//! failed turn as `is_error` with a `subtype` other than `success`, the spend in `total_cost_usd`
//! and per model in `modelUsage` (the session's own `usage`, snake case, beside it), and the
//! refused tool uses in `permission_denials`. The surface is pinned in (realm @nick/craft, node #449).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::AgentError;

/// Tokens a run spent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl Usage {
    /// Every token, cached ones included; `None` past what a count holds, which is unknown and
    /// never a clamped number (realm @nick/craft, node #892).
    #[must_use]
    pub fn total(&self) -> Option<u64> {
        self.input
            .checked_add(self.output)?
            .checked_add(self.cache_read)?
            .checked_add(self.cache_write)
    }

    /// `other` added part by part; `None` when a part's sum is past what a count holds.
    #[must_use]
    pub fn checked_add(&self, other: &Self) -> Option<Self> {
        Some(Self {
            input: self.input.checked_add(other.input)?,
            output: self.output.checked_add(other.output)?,
            cache_read: self.cache_read.checked_add(other.cache_read)?,
            cache_write: self.cache_write.checked_add(other.cache_write)?,
        })
    }
}

/// Spends summed as a host said them, one at a time: unknown while none was said, and unknown for
/// good once a part's sum is past what a count holds — never a clamped number (realm @nick/craft,
/// node #892).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tally {
    #[default]
    Unsaid,
    Sum(Usage),
    Past,
}

impl Tally {
    /// `other` added to what is known so far; the first known spend starts the sum.
    pub fn add(&mut self, other: &Usage) {
        *self = match *self {
            Self::Unsaid => Self::Sum(*other),
            Self::Sum(sum) => sum.checked_add(other).map_or(Self::Past, Self::Sum),
            Self::Past => Self::Past,
        };
    }

    /// The sum, when every spend said was summed.
    #[must_use]
    pub const fn usage(self) -> Option<Usage> {
        match self {
            Self::Sum(u) => Some(u),
            Self::Unsaid | Self::Past => None,
        }
    }
}

/// A price a host said for one step or request, kept only when it is a finite, non-negative number.
#[must_use]
pub fn price(said: Option<f64>) -> Option<f64> {
    said.filter(|c| c.is_finite() && *c >= 0.0)
}

/// What a run spent, as its host said it; each part `None` when it said none, which is unknown and
/// never zero (realm @nick/craft, node #892).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Spent {
    pub usage: Option<Usage>,
    pub cost_usd: Option<f64>,
}

impl Spent {
    /// What the run whose outcome this is spent: its reply's, or what its host still said beside
    /// no answer (`NoAnswer`, `Denied`) or a failure it printed (`Quit`); any other failure — a
    /// spawn, a timeout, a delegated run's failed turn — carries none.
    #[must_use]
    pub fn of(outcome: &Result<AgentReply, AgentError>) -> Self {
        match outcome {
            Ok(r) => Self {
                usage: r.usage,
                cost_usd: r.cost_usd,
            },
            Err(AgentError::NoAnswer { spent, .. }) => *spent,
            Err(AgentError::Denied { spent, .. } | AgentError::Quit { spent, .. }) => **spent,
            Err(_) => Self::default(),
        }
    }
}

/// What one run answered and spent.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgentReply {
    /// The shaped answer, when a schema was given.
    pub structured: Option<serde_json::Value>,
    /// The final text.
    pub text: Option<String>,
    /// What the run spent, as its host reported it; `None` when the host reports no spend, which is
    /// unknown and never zero (realm @nick/craft, node #892).
    pub usage: Option<Usage>,
    /// Its price in dollars as the host reported it; `None` when it reported none.
    pub cost_usd: Option<f64>,
    /// Refused tool uses as `Tool(command or path)`: what to allow when an answer came back empty.
    pub denials: Vec<String>,
    /// Identity reported by the host, never the request's model or agent selection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<Identity>,
}

/// Host evidence of the identities that actually answered (realm @nick/craft, node #825).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub models: Vec<String>,
    pub source: String,
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    subtype: Option<String>,
    #[serde(default)]
    is_error: bool,
    #[serde(default)]
    result: Option<String>,
    #[serde(default)]
    structured_output: Option<serde_json::Value>,
    #[serde(default)]
    total_cost_usd: Option<f64>,
    #[serde(default)]
    usage: Option<SessionUsage>,
    #[serde(default, rename = "modelUsage")]
    model_usage: BTreeMap<String, ModelUsage>,
    #[serde(default)]
    permission_denials: Vec<Denial>,
}

#[derive(Deserialize, Default)]
struct SessionUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
}

#[derive(Deserialize)]
struct Denial {
    #[serde(default)]
    tool_name: Option<String>,
    #[serde(default)]
    tool_input: serde_json::Map<String, serde_json::Value>,
}

const DENIAL_DETAIL: usize = 80;

impl Denial {
    fn describe(&self) -> String {
        let what = ["command", "file_path", "pattern", "skill"]
            .iter()
            .find_map(|k| self.tool_input.get(*k).and_then(serde_json::Value::as_str))
            .unwrap_or_default();
        let squashed: String = what
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(DENIAL_DETAIL)
            .collect();
        format!("{}({squashed})", self.tool_name.as_deref().unwrap_or("?"))
    }
}

impl Raw {
    /// Every model's spend summed, else the session's own; `None` when the reply says neither.
    fn usage(&self) -> Option<Usage> {
        if self.model_usage.is_empty() {
            let s = self.usage.as_ref()?;
            return Some(Usage {
                input: s.input_tokens,
                output: s.output_tokens,
                cache_read: s.cache_read_input_tokens,
                cache_write: s.cache_creation_input_tokens,
            });
        }
        let mut sum = Tally::default();
        for m in self.model_usage.values() {
            sum.add(&Usage {
                input: m.input_tokens,
                output: m.output_tokens,
                cache_read: m.cache_read_input_tokens,
                cache_write: m.cache_creation_input_tokens,
            });
        }
        sum.usage()
    }
}

/// Reads a reply; with `with_schema`, an answer without a structured object is an error.
///
/// # Errors
/// Unreadable JSON, a failed turn, or a missing structured object under a schema.
pub fn parse(stdout: &str, with_schema: bool) -> Result<AgentReply, AgentError> {
    // Through a Value first: serde would read a struct from a JSON array as well.
    let value: serde_json::Value = serde_json::from_str(stdout).map_err(AgentError::Unreadable)?;
    if !value.is_object() {
        return Err(AgentError::NotAnObject);
    }
    let raw: Raw = serde_json::from_value(value).map_err(AgentError::Unreadable)?;
    let subtype = raw.subtype.clone().unwrap_or_default();
    if raw.is_error || subtype != "success" {
        return Err(AgentError::Failed { subtype });
    }
    let structured = raw
        .structured_output
        .clone()
        .filter(serde_json::Value::is_object);
    if with_schema && structured.is_none() {
        return Err(AgentError::NoStructuredOutput);
    }
    Ok(AgentReply {
        identity: (!raw.model_usage.is_empty()).then(|| Identity {
            agent: None,
            models: raw.model_usage.keys().cloned().collect(),
            source: "claude.modelUsage".into(),
        }),
        usage: raw.usage(),
        cost_usd: price(raw.total_cost_usd),
        denials: raw
            .permission_denials
            .iter()
            .map(Denial::describe)
            .collect(),
        text: raw.result,
        structured,
    })
}

#[cfg(test)]
mod tests;
