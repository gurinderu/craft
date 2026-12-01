//! The audit carries the Rust audit's decision memory (realm @nick/craft, nodes #150, #230,
//! #602): one recall, then the review's own decision and rule judges over verified findings.
//! The saved result is shared by the report and record; a new pass re-applies the same records
//! to its new settled pool, without recalling again. Old states have no memory component.

use craft_review::memory::Memory;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::state::AuditState;

mod flow;
mod recall;

pub(crate) use flow::advance;
pub(crate) use recall::{open, take};

/// The memory between steps, including the findings and pairs pending judges were asked about.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AuditMemory {
    pub inner: Memory,
    pub recalled: bool,
    pub findings: Vec<Value>,
    pub notes: Vec<String>,
    pub reraised: usize,
    pub complete: bool,
}

impl AuditMemory {
    /// The report's decisions, deferrals, rules and provenance, using the review's own sections.
    #[must_use]
    pub fn report(&self) -> String {
        let mut out = self.inner.report(&[], &self.findings);
        for note in &self.notes {
            out.push_str(&format!("\n- {note}"));
        }
        for note in self.inner.source.degraded_notes() {
            out.push_str(&format!("\n- DEGRADED: {note}"));
        }
        out.push('\n');
        out
    }

    /// What was set aside remains observable in the record, with the same marks as the report.
    #[must_use]
    pub fn record(&self) -> Value {
        let aside = &self.inner.set_aside;
        let count = |kind: &str| aside.iter().filter(|f| f["priorKind"] == kind).count();
        json!({
            "applied": aside.len(),
            "deferred": count("question"),
            "covered": count("rule"),
            "reraised": self.reraised,
            "setAside": aside,
            "notes": self.notes,
            "refused": self.inner.refused,
            "ruleNotices": self.inner.rule_notices,
        })
    }
}

/// The audited paths, once, in scout order, for the review's recall and pair bounds.
fn paths(s: &AuditState) -> Vec<String> {
    let mut paths = Vec::new();
    for part in &s.scout.parts {
        for batch in &part.batches {
            for file in &batch.files {
                if !paths.contains(&file.path) {
                    paths.push(file.path.clone());
                }
            }
        }
    }
    paths
}
