//! The code graph as the dimensions are given it (realm @nick/craft, nodes #774, #530): read once at
//! the start by the review's own client of codebase-memory-mcp — found, indexed and bounded as the
//! review's consumers list is ([`craft_review::consumers::whole_graph`]) —, its whole-project rows
//! turned into each dimension's bounded part ([`super::facts`]) and kept in the state, so every
//! pass's prompt is told the same. Without the graph, or when its questions fail, the prompt says
//! so and the agent builds its picture itself. A Rust dimension is told what the binary read of
//! its track instead ([`fact_block`]).

use std::path::Path;

use crate::batch::Batch;
use crate::scout::Scouted;

use super::facts::{self, Audited};
use super::{DimensionSetup, Dimensions, GENERAL};

/// The files the scout's parts took.
#[must_use]
pub fn audited(scout: &Scouted) -> Audited {
    scout
        .parts
        .iter()
        .flat_map(|p| &p.batches)
        .flat_map(Batch::paths)
        .collect()
}

/// The dimensions a start opens for the repository at `root`: the language-independent ones and
/// those of a Rust track ([`super::rust`]), and what the graph says to them, or why it said nothing;
/// none asked, each named skipped; no file audited, none.
#[must_use]
pub fn open(root: &Path, scout: &Scouted, setup: Option<&DimensionSetup>) -> Dimensions {
    let mut d = Dimensions {
        skipped: setup.is_none(),
        ..Dimensions::default()
    };
    if scout.audited() == 0 {
        return d;
    }
    d.selected = GENERAL.iter().map(|n| (*n).to_owned()).collect();
    if scout.parts.iter().any(|p| p.profile == "rust") {
        let survey = super::rust::survey(root, scout);
        let (on, off) = survey.select();
        d.selected.extend(on);
        d.unneeded = off;
        d.facts = survey.facts().into_iter().collect();
    }
    let Some(setup) = setup else {
        return d;
    };
    let asked = (setup.projects.as_deref(), setup.probe.as_str());
    match craft_review::consumers::whole_graph(root, asked, &setup.cancel) {
        Ok(w) => {
            let files = audited(scout);
            d.graph = [
                ("architecture", facts::architecture::text(&w, &files)),
                ("dead-code", facts::callers::dead_code(&w, &files)),
                ("test-health", facts::callers::test_health(&w, &files)),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect();
        }
        Err(why) => d.graph_skipped = why.to_string(),
    }
    d
}

/// [`open`] on a thread of its own while `work` runs on this one, as a review reads its consumers
/// list beside its gate; a read that panicked gives the dimensions no graph, saying so.
pub fn beside(
    root: &Path,
    scout: &Scouted,
    setup: Option<&DimensionSetup>,
    work: impl FnOnce(),
) -> Dimensions {
    let read = std::thread::scope(|threads| {
        let read = threads.spawn(|| open(root, scout, setup));
        work();
        read.join()
    });
    read.unwrap_or_else(|_| unread(root, scout, setup))
}

/// The dimensions of a start whose graph read died: those it selects, asking no graph, saying so.
pub(crate) fn unread(root: &Path, scout: &Scouted, setup: Option<&DimensionSetup>) -> Dimensions {
    Dimensions {
        skipped: setup.is_none(),
        graph_skipped: "the code graph's read stopped before it answered".into(),
        ..open(root, scout, None)
    }
}

/// What the prompt of dimension `name` is told of the graph; "" for one it has no part for.
#[must_use]
pub fn block(d: &Dimensions, name: &str) -> String {
    if !super::GRAPHED.contains(&name) {
        return String::new();
    }
    if let Some(part) = d.graph.get(name) {
        return format!(
            "CODE GRAPH: craft read codebase-memory-mcp's index of this checkout for you (you have \
             no graph tool of your own). It names the calls it could resolve: a call through a \
             trait object, an interface, a callback, a function passed by value, a macro, \
             reflection or a framework that calls by name is no edge, and a test in an inline \
             test module of a source file counts as a caller outside a test file. Each count is \
             a lead, never a finding: confirm it in the code before you report it, and name the \
             graph in `evidence` when you used it.\n{part}"
        );
    }
    let why = if d.graph_skipped.is_empty() {
        "no graph was read"
    } else {
        &d.graph_skipped
    };
    format!(
        "CODE GRAPH: none — {why}. Build the picture yourself from the code (module declarations, \
         imports, Grep for each name) and say in `evidence` that no graph was given and how you \
         built it instead.\n"
    )
}

/// What the prompt of a Rust dimension `name` is told of its track; "" for none.
#[must_use]
pub fn fact_block(d: &Dimensions, name: &str) -> String {
    d.facts.get(name).map_or_else(String::new, |f| {
        format!("FOUND BY THE AUDIT (before any agent): {f}")
    })
}

#[cfg(test)]
mod tests;
