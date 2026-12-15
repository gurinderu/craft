//! Retained native execution snapshots (realm @nick/craft, nodes #818, #819, #824).
mod path;
mod read;
mod write;

pub use path::{path_name, resolved};
pub use read::read;
pub use write::publish;

use serde::{Deserialize, Serialize};

/// One invocation of the native driver, including a resumed invocation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub schema_version: u32,
    pub id: String,
    /// Canonical run directory: stable across resumes, distinct from this execution's `id`.
    pub run: Option<String>,
    pub repo: String,
    pub kind: String,
    pub backend: String,
    pub pid: u32,
    pub process_identity: Option<String>,
    pub started_ms: u64,
    pub updated_ms: u64,
    pub finished_ms: Option<u64>,
    pub phase: String,
    pub status: String,
    pub verdict: Option<String>,
    pub report: Option<String>,
    pub attempts: Vec<Attempt>,
}

/// A task dispatch, never replaced by its next attempt. Requested identity is not evidence of
/// actual identity (realm @nick/craft, nodes #465, #825).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Attempt {
    pub id: String,
    pub label: String,
    pub phase: String,
    pub round: usize,
    pub attempt: usize,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub tier: String,
    pub actual_agent: Option<String>,
    pub actual_models: Vec<String>,
    pub identity_source: Option<String>,
    pub started_ms: u64,
    pub finished_ms: Option<u64>,
    pub status: String,
    pub reason: Option<String>,
    pub tokens: Option<u64>,
    pub cost_usd: Option<f64>,
}

/// Stored state together with its owner's state as observed now.
#[derive(Debug, Clone, PartialEq)]
pub struct Observed {
    pub snapshot: Snapshot,
    pub status: String,
}

/// Milliseconds since the Unix epoch.
#[must_use]
pub fn now_ms() -> u64 {
    u64::try_from(crate::time::now_ms()).unwrap_or_default()
}

impl Snapshot {
    /// New execution identity, even for a resume of the same run.
    ///
    /// # Errors
    /// When the operating system cannot supply an execution identifier.
    pub fn new(repo: String, kind: String, backend: String) -> Result<Self, crate::StoreError> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes)
            .map_err(|e| crate::StoreError::Refused(format!("execution identity: {e}")))?;
        let id = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let now = now_ms();
        Ok(Self {
            schema_version: 1,
            id,
            run: None,
            repo,
            kind,
            backend,
            pid: std::process::id(),
            process_identity: crate::process_identity::query(std::process::id())
                .ok()
                .flatten(),
            started_ms: now,
            updated_ms: now,
            finished_ms: None,
            phase: "start".into(),
            status: "running".into(),
            verdict: None,
            report: None,
            attempts: Vec::new(),
        })
    }

    /// Seal the execution and every attempt still active. A review verdict is independent.
    pub fn finish(&mut self, succeeded: bool) {
        let now = now_ms();
        self.updated_ms = now;
        self.finished_ms = Some(now);
        self.status = if succeeded { "finished" } else { "interrupted" }.into();
        for attempt in &mut self.attempts {
            if attempt.finished_ms.is_none() {
                attempt.finished_ms = Some(now);
                attempt.status = "interrupted".into();
            }
        }
    }
}

#[cfg(test)]
mod tests;
