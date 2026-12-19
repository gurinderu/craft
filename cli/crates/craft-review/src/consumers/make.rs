//! The list built: the change's symbols read from its zero-context diff, their consumers found,
//! or why no list could be built.

use std::path::Path;

use super::answer::Answer;
use super::graph::{self, GraphError, graph_found};
use super::{Consumers, changed, kept, list};
use crate::cancel::Cancel;
use crate::project::CodeGraph;

impl Consumers {
    /// A list that was not built, saying why.
    #[must_use]
    pub fn failed(why: impl Into<String>) -> Self {
        Self {
            failed: why.into(),
            ..Self::default()
        }
    }
}

/// Where the graph's index locks are kept: beside the profiles, `~/.craft/cbm-locks` for a
/// review's `~/.craft/projects`; a scratch directory with none.
pub(super) fn locks_beside(projects: Option<&Path>) -> std::path::PathBuf {
    projects
        .and_then(Path::parent)
        .map_or_else(crate::consumers::cbm::scratch_locks, |h| {
            h.join("cbm-locks")
        })
}

/// The list for the change of the checkout `cwd` is in, the code graph asked when the reviewer's
/// profiles in `projects` say it answers, its answer kept beside them per head ([`kept_beside`]),
/// its name search and the graph's questions run until `cancel` is; a list that says why it was
/// not built when the checkout's top cannot be read.
#[must_use]
pub fn of_checkout(
    cwd: &Path,
    (projects, probe, metrics): (Option<&Path>, &str, bool),
    diff: &crate::git::Diff,
    cancel: &Cancel,
) -> Consumers {
    let (locks, kept) = (locks_beside(projects), kept_beside(projects));
    match crate::git::toplevel(cwd) {
        Ok(top) => {
            let graph = (graph_found(projects, &top, probe), locks.as_path(), metrics);
            build_until(&top, diff, graph, (kept.as_deref(), cancel))
        }
        Err(e) => Consumers::failed(format!("the checkout's top could not be read: {e}")),
    }
}

/// The list for the change of the working tree at `top` against `diff`'s merge-base (as the
/// lenses' diff), over its changed files, the graph asked when `graph` names one; a list that
/// says why it was not built when the change's diff cannot be read.
#[must_use]
pub fn build(
    top: &Path,
    diff: &crate::git::Diff,
    graph: Result<CodeGraph, GraphError>,
) -> Consumers {
    let locks = crate::consumers::cbm::scratch_locks();
    build_until(
        top,
        diff,
        (graph, &locks, false),
        (None, &Cancel::default()),
    )
}

/// [`build`], the graph indexed for the metrics lenses too, though the change has no symbol.
#[must_use]
pub fn build_for_metrics(
    top: &Path,
    diff: &crate::git::Diff,
    graph: Result<CodeGraph, GraphError>,
) -> Consumers {
    let locks = crate::consumers::cbm::scratch_locks();
    build_until(top, diff, (graph, &locks, true), (None, &Cancel::default()))
}

/// Where the graph's answers are kept per head: beside the profiles, `~/.craft/cbm-answers` for a
/// review's `~/.craft/projects`; none without them (realm @nick/craft, node #89).
pub(super) fn kept_beside(projects: Option<&Path>) -> Option<std::path::PathBuf> {
    projects.and_then(Path::parent).map(|h| h.join(kept::DIR))
}

/// [`build`], its name search and the graph's questions run until `cancel` is; the graph's answer
/// taken from `kept` when a run of the same head kept one there, else asked and kept there when
/// it lasts (realm @nick/craft, node #89).
pub(super) fn build_until(
    top: &Path,
    diff: &crate::git::Diff,
    (graph, locks, metrics): (Result<CodeGraph, GraphError>, &Path, bool),
    (kept, cancel): (Option<&Path>, &Cancel),
) -> Consumers {
    let text = match crate::git::zero_context_diff(top, diff.since()) {
        Ok(text) => text,
        Err(e) => return Consumers::failed(format!("the change's diff could not be read: {e}")),
    };
    let changed = crate::gate::lines::Lines::parse(&text);
    let removed = crate::gate::lines::removals(&text);
    let found = changed::changed(top, &diff.files, &changed, &removed, list::SYMBOLS_MAX);
    // Nothing to ask of it, and no metrics lens to read it: the graph is not indexed either.
    let graph = graph.and_then(|g| {
        if found.symbols.is_empty() && !metrics {
            Err(GraphError::NothingToAsk)
        } else {
            Ok(g)
        }
    });
    let key = match (&graph, kept) {
        (Ok(g), Some(_)) => {
            let bounds = (g.tool.as_str(), graph::walk(&g.tool));
            kept::key(top, diff, bounds, &found.symbols, metrics)
        }
        _ => None,
    };
    let at = key.as_ref().zip(kept);
    let ask = || {
        let ready = graph.and_then(|g| graph::ready(top, &diff.merge_base, (&g, locks), cancel));
        Answer::of(ready, &found.symbols, &changed, metrics)
    };
    let (answer, reused) = kept::answered(at, ask, cancel);
    let callers = answer.callers.as_ref().map(|a| a.callers.as_slice());
    let mut out = list::assemble(top, &changed, &found.symbols, cancel, callers);
    answer.into_list(&mut out);
    out.graph_reused = reused;
    out.unplaced = found.unplaced;
    out.unlisted = found.unlisted;
    out.unreadable = found.unreadable;
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{kept_beside, locks_beside};

    #[test]
    fn the_index_locks_sit_beside_the_profiles_or_in_a_scratch_directory_without_them() {
        assert_eq!(
            locks_beside(Some(Path::new("/h/.craft/projects"))),
            Path::new("/h/.craft/cbm-locks")
        );
        assert_eq!(locks_beside(None), crate::consumers::cbm::scratch_locks());
    }

    #[test]
    fn the_answers_are_kept_beside_the_profiles_and_nowhere_without_them() {
        assert_eq!(
            kept_beside(Some(Path::new("/h/.craft/projects"))),
            Some(Path::new("/h/.craft/cbm-answers").to_path_buf())
        );
        assert_eq!(kept_beside(None), None);
    }
}
