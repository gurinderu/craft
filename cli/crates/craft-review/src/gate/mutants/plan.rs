//! What the worker planned and ran, as `plan.json` beside its result (realm @nick/craft, node
//! #902): how many mutants the change holds, which tests each package's ran, and each cargo-mutants
//! run with how many it chose — written before each run starts, so the join reads a run cut short
//! against what it was to test.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::narrow::Tests;

pub(crate) const PLAN: &str = "plan.json";
/// Where each cargo-mutants run writes, one directory a run, under the mutants' directory.
pub(crate) const RUNS: &str = "runs";

/// The worker's plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Plan {
    /// How many mutants the change holds.
    pub found: u32,
    pub packages: Vec<Package>,
    /// Each cargo-mutants run, in the order they ran.
    pub runs: Vec<Run>,
}

/// A package holding mutants of the change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Package {
    pub name: String,
    pub tests: Tests,
    /// The files holding its mutants, relative to the workspace, in the list's order.
    pub files: Vec<String>,
    pub found: u32,
    /// What one of its mutants was estimated to cost, in milliseconds, when more than the first
    /// ones were planned by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each_ms: Option<u64>,
}

/// One cargo-mutants run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Run {
    pub package: String,
    /// Its directory under [`RUNS`].
    pub dir: String,
    /// How many mutants it was given.
    pub chosen: u32,
}

impl Plan {
    /// How many mutants its runs were given.
    pub fn chosen(&self) -> u32 {
        self.runs.iter().map(|r| r.chosen).sum()
    }

    /// The plan the worker in `dir` wrote; none when it wrote none, or none that reads.
    pub fn read(dir: &Path) -> Option<Plan> {
        let text = std::fs::read_to_string(dir.join(PLAN)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Writes it to `dir`, whole or not at all.
    pub fn write(&self, dir: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string(self).map_err(std::io::Error::other)?;
        let tmp = dir.join(format!("{PLAN}.tmp"));
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, dir.join(PLAN))
    }
}
