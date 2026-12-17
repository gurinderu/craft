//! The graph's budget for its questions counts from when its index is ready, and a run tells
//! whether it found the index ready as it stood or had to bring it there (realm @nick/craft, node
//! #89): only the first's time-cut answer is kept.

use std::path::Path;
use std::time::Duration;

use super::{fixture, repo_root};
use crate::cancel::Cancel;
use crate::consumers::graph::{self, Ready};
use crate::gate::tests::exe;
use crate::project::CodeGraph;

/// A stand-in graph at the fixture's root whose index takes `secs` and, when `changes`, moves
/// the time its graph was made on.
fn indexing(t: &Path, secs: u32, changes: bool) -> CodeGraph {
    let tool = t.join("cbm");
    let marker = t.join("indexed");
    let at = |day: u8| {
        format!(
            r#"{{"status":"ready","indexed_at":"2099-01-0{day}T00:00:00Z","root_path":"{}"}}"#,
            repo_root(t)
        )
    };
    let touch = if changes {
        format!("touch '{}'; ", marker.display())
    } else {
        String::new()
    };
    let script = format!(
        "#!/bin/sh\ncase \"$3\" in\n index_repository) sleep {secs}; {touch}echo '{{\"status\":\"indexed\"}}';;\n index_status) if [ -e '{m}' ]; then echo '{b}'; else echo '{a}'; fi;;\nesac\n",
        m = marker.display(),
        a = at(1),
        b = at(2),
    );
    exe::write_executable(&tool, &script).unwrap();
    CodeGraph::indexed(&tool.display().to_string(), "p")
}

fn ready(t: &Path, g: &CodeGraph) -> Ready {
    let repo = t.join("repo");
    let diff = super::diff_of(&repo);
    let locks = t.join("locks");
    let r = graph::ready(&repo, &diff.merge_base, (g, &locks), &Cancel::default());
    r.unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_questions_budget_starts_once_the_index_is_ready() {
    let t = tempfile::tempdir().unwrap();
    fixture(t.path(), "");
    let r = ready(t.path(), &indexing(t.path(), 3, false));
    let budget = crate::consumers::cbm::Cbm::new("x").budget;
    // An index of 3 s would leave at most 87 s of a budget counted from before it.
    assert!(
        r.time_left() + Duration::from_millis(1500) > budget,
        "{:?}",
        r.time_left()
    );
}

#[test]
fn an_index_its_run_moved_on_is_unsettled_and_one_it_left_as_it_stood_is_not() {
    let t = tempfile::tempdir().unwrap();
    fixture(t.path(), "");
    let g = indexing(t.path(), 0, true);
    assert!(
        ready(t.path(), &g).unsettled,
        "the first index moved the graph on"
    );
    assert!(!ready(t.path(), &g).unsettled, "the index stood as it was");
    let fresh = tempfile::tempdir().unwrap();
    fixture(fresh.path(), "");
    let g = indexing(fresh.path(), 0, false);
    assert!(
        !ready(fresh.path(), &g).unsettled,
        "an index that found nothing changed"
    );
}
