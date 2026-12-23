//! The consumers list (realm @nick/craft, node #529): `craft review start` prepares, before it
//! hands out lenses, the lines of the head checkout that name each symbol the diff changes or
//! adds outside the changed lines — callers, implementors, places passing it as a value — with
//! file and line, within a per-symbol and a per-run budget. It unions the code graph's callers,
//! when the reviewer's profile says the graph answers and its index is not older than the base,
//! with a name search, always run, because the graph loses edges, and, for a name too common to
//! search by text, a structural search of the paths that reach it. The run keeps the whole list;
//! each lens task gets its scope's part of it, cut to a budget, and marks every line it is shown
//! (realm `@nick/craft`, node #625); the report says which sources built it. Rust symbols only.

use serde::{Deserialize, Serialize};

mod answer;
mod attrs;
mod braces;
pub mod cbm;
mod changed;
mod fresh;
mod gaps;
mod graph;
mod kept;
mod list;
mod make;
mod names;
mod order;
mod removed;
mod save;
mod scope;
mod section;
pub(crate) mod source;
mod symbols;
#[cfg(test)]
mod tests;
mod text;

pub use graph::{
    GraphError, Measured, Whole, craft_project, graph_found, graph_of, is_test_file, whole_graph,
};
pub use make::{build, build_for_metrics, of_checkout};
pub use save::{keep, prepare};
pub use section::{gap_line, section};
pub use text::{confined_block, lens_block, seam_block, seam_sites, slice_block};

/// The name search's name in the report and on a site.
pub const NAME_SEARCH: &str = "name search";
/// The one profile whose lenses and seam pass are handed the list: its lines are that track's.
pub const PROFILE: &str = "rust";
/// The structural search's: the paths that reach a changed item whose name is too common to
/// search by text.
pub const STRUCTURAL: &str = "structural search";
/// The code graph's.
pub const GRAPH: &str = "codebase-memory";
/// The run directory's file holding the whole list.
pub const FILE: &str = "consumers.json";
/// A site's kind when its line declares another item of the symbol's name: a trait method's
/// implementation or a same-named method of a sibling.
pub const SAME_NAME: &str = "declares the same name";

/// One line that names a changed symbol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    pub file: String,
    pub line: u32,
    pub text: String,
    /// The sources that found it.
    pub from: Vec<String>,
    /// What the line is, when not a plain use: [`SAME_NAME`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
}

/// A changed symbol and the lines that name it, as many as the budgets keep.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub name: String,
    pub file: String,
    pub line: u32,
    pub sites: Vec<Site>,
}

/// What a run's list came to. Every field optional, so a state written before it reads as a run
/// that built none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Consumers {
    /// Why no list could be built at all: the change's diff or its checkout could not be read, or
    /// the build stopped.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub failed: String,
    /// The sources that built the list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    /// Why the code graph was not one of them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub graph_skipped: String,
    /// The graph's answer taken as an earlier run of this head kept it, not asked again, and when
    /// that run kept it (realm @nick/craft, node #89): the report's alone, never a lens's brief.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub graph_reused: String,
    /// Whether the binary brought the graph's index to this checkout, ready to ask: the consumers
    /// list's source, and the metrics lenses' gate (realm @nick/craft, node #529).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub graph_indexed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<Listed>,
    /// The graph's numbers for each function the change touches, read for the metrics lenses and
    /// their verifier when one takes part ([`graph::graph_metrics`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metrics: Vec<Measured>,
    /// Why no numbers were read, though the graph was ready.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub metrics_failed: String,
    /// The changed files whose functions' numbers were not read, each with why: `file (why)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metrics_unread: Vec<String>,
    /// The changed files the graph answered no function for: none there, or a name it does not
    /// hold, which the two cannot tell apart (realm @nick/craft, node #613).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metrics_empty: Vec<String>,
    /// The changed symbols not searched by name: too common a name, or the search failed, each with
    /// why when it is not the name alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsearched: Vec<String>,
    /// The changed lines (`file:line`) in no item the list could name, so no symbol of theirs
    /// was searched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unplaced: Vec<String>,
    /// The changed symbols past the per-run limit, neither searched by name nor asked of the graph:
    /// `name (file)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlisted: Vec<String>,
    /// The changed Rust files whose symbols were not read, each with why: `file (why)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<String>,
    /// How many of the graph's callers no line of head's span names the symbol in.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub graph_unlocated: usize,
    /// The symbols whose graph callers were not asked, each with why (the time bound, a failed
    /// question): `name (why)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graph_unasked: Vec<String>,
    /// The files of graph callers that could not be read in head, or lie outside the repository,
    /// each with why: `file (why)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graph_unreadable: Vec<String>,
    /// The symbols whose graph callers were cut at the per-symbol limit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graph_truncated: Vec<String>,
    /// How many lines past the whole list's hard cap no file holds.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub capped: usize,
    /// Where the whole list is written.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

impl Consumers {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the code graph answered all it was asked, or had nothing to answer: no symbol to ask
    /// it of, or an index that holds no numbers. A file its numbers left out ([`Self::metrics_unread`])
    /// is no part of that: most are left out by the index itself, the same on every run.
    #[must_use]
    pub fn graph_answered(&self) -> bool {
        let but = |why: &str, none: &GraphError| why.is_empty() || why == none.to_string();
        self.failed.is_empty()
            && but(&self.graph_skipped, &GraphError::NothingToAsk)
            && but(&self.metrics_failed, &GraphError::NoNumbers)
            && self.graph_unasked.is_empty()
    }

    /// How many lines the list holds.
    #[must_use]
    pub fn lines(&self) -> usize {
        self.symbols.iter().map(|s| s.sites.len()).sum()
    }

    /// Each line the list holds as `file:line`, once, in the list's order.
    #[must_use]
    pub fn sites(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in self.symbols.iter().flat_map(|s| &s.sites) {
            let site = format!("{}:{}", s.file, s.line);
            if !out.contains(&site) {
                out.push(site);
            }
        }
        out
    }
}
