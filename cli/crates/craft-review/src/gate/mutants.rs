//! Mutants of the change's own lines (realm @nick/craft, node #648): whether a test fails when a
//! changed line breaks has one answer, and cargo-mutants gives it, so the binary runs it rather
//! than a lens reasoning about it. `review start` launches it once the Rust gate's checks passed and
//! cargo-mutants answers where the gate's cargo ran ([`launch`]), as a process of its own that
//! bounds itself ([`worker`]): the driver gives `start` 600 s, most of which the gate and the
//! sources already take, so the mutants run beside the lens rounds. When the rounds end the binary
//! joins it ([`join`]), waiting until it ends or its budget is spent ([`wait`]), and each mutant
//! that survived in a function the change touched is pooled as a tool's finding ([`findings`]). Every run says what came of them: run, run short, or not run
//! and why. Unix only: elsewhere the run says they did not run.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

mod baseline;
mod command;
mod findings;
mod join;
mod launch;
mod left;
mod listed;
mod narrow;
mod outcomes;
mod passes;
mod plan;
mod said;
mod sample;
mod scratch;
mod spawn;
mod tree;
mod wait;
mod worker;

#[cfg(test)]
use join::join;
pub(crate) use join::{abandon, join_now};
pub(crate) use launch::{Launch, launch};
pub(crate) use wait::STEP;
pub use wait::{stop_waiting, waiting};
pub use worker::work;

/// How long the mutants may run by default: beside the lens rounds, which take longer on most
/// changes (realm @nick/craft, node #649: to be measured).
pub const BUDGET: Duration = Duration::from_mins(10);
/// The run directory's part the worker writes into.
const DIR: &str = "mutants";

/// How a run's mutants are run.
#[derive(Debug, Clone)]
pub struct MutantsSetup {
    /// The craft binary, whose hidden `__craft-mutants` command is the worker.
    pub exe: PathBuf,
    pub budget: Duration,
    /// Off in the reviewer's profile.
    pub off: bool,
    /// The program cargo is: `cargo`, or a stand-in under test.
    pub cargo: String,
    /// The program nix is, for the dev shell: `nix`, or a stand-in under test.
    pub nix: String,
    /// Why the reviewer's profile's `[mutants]` section could not be read, the defaults taken; ''
    /// when it was.
    pub note: String,
    /// Where the worker makes the checkout's copy: `.craft/scratch/mutants` under the user's home
    /// when none, as a review runs; a place of its own under test.
    pub scratch: Option<PathBuf>,
}

/// Where a run's mutants stand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Mutants {
    /// The worker's directory, while it is to be joined; empty when none was launched.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dir: String,
    /// The checkout's top level and the workspace it ran in, repository-relative.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub top: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub workspace: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// Whether `base` is a delta's synthetic base, read as a commit itself
    /// ([`crate::git::Since`]); a state written before it reads as not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exact: bool,
    /// Its budget, and when it was launched (milliseconds since the epoch): the join waits until
    /// that budget is spent ([`wait`]); 0 in a state written before they were kept.
    #[serde(skip_serializing_if = "is_zero")]
    pub budget_secs: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub launched_ms: u64,
    /// Whether it was joined.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub joined: bool,
    /// How a launched run fell short of what it was to run, '' when it did not — which a planned
    /// sample does not either, though it answers for a part of the change ([`Self::answer`]): the
    /// tests lens was told the mutants answer whether a test fails on a broken changed line, so a
    /// run that fell short is a weaker review, said as degraded, not only noted.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub short: String,
    /// How much of the change they answered for.
    pub answer: Answer,
}

/// How much of the change its mutants answered for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    /// None of it: never launched, abandoned, or ended before any mutant was tested.
    #[default]
    Nothing,
    /// Some of its mutants were tested, the rest cut off or left out of the sample.
    Part,
    /// All of it, or a change with nothing they could run on.
    Whole,
}

impl Answer {
    fn is_nothing(self) -> bool {
        self == Self::Nothing
    }
}

impl Mutants {
    /// Whether none was launched.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.dir.is_empty()
    }

    /// Whether there is nothing of them to keep in the run's state.
    #[must_use]
    pub fn says_nothing(&self) -> bool {
        self.is_none() && self.answer.is_nothing()
    }

    /// Whether a worker was launched and not yet joined.
    #[must_use]
    pub fn running(&self) -> bool {
        !self.dir.is_empty() && !self.joined
    }

    /// The degraded note of a launched run that fell short of what it was to run.
    #[must_use]
    pub fn degraded_note(&self) -> Option<String> {
        (!self.short.is_empty()).then(|| {
            format!(
                "the tests lens left to the mutants whether a test fails when a changed line breaks, and they gave no whole answer: {}",
                self.short
            )
        })
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// Why the worker could not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum MutantsError {
    #[error("{what}: {source}")]
    Io {
        what: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{what}: {source}")]
    Json {
        what: String,
        #[source]
        source: serde_json::Error,
    },
}

/// The line a run says when they do not run.
fn not_run(why: &str) -> String {
    format!("mutants of the change did not run: {why}")
}

#[cfg(test)]
mod outside_tests;
#[cfg(test)]
mod tests;
