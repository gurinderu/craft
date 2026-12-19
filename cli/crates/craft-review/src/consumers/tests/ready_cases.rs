//! Readiness edge cases of `graph::ready`: a stop before indexing never launches `reindex`, and
//! both a first index (`before == None`) and a `root_path` change mark the index unsettled.

use std::path::Path;

use super::{diff_of, fixture, repo_root};
use crate::cancel::Cancel;
use crate::consumers::cbm::CbmError;
use crate::consumers::graph::{self, GraphError};
use crate::gate::tests::exe;
use crate::project::CodeGraph;

/// Stand-in graph whose `index_status` prints `before` until `index_repository` runs (creating a
/// marker and logging to `reindexed`), and `after` once it has.
fn stand_in(t: &Path, before: &str, after: &str) -> CodeGraph {
    let tool = t.join("cbm");
    let marker = t.join("indexed");
    let log = t.join("reindexed");
    let script = format!(
        "#!/bin/sh\ncase \"$3\" in\n index_repository) echo x >> '{log}'; touch '{m}'; echo '{{\"status\":\"indexed\"}}';;\n index_status) if [ -e '{m}' ]; then echo '{after}'; else echo '{before}'; fi;;\nesac\n",
        log = log.display(),
        m = marker.display(),
    );
    exe::write_executable(&tool, &script).unwrap();
    CodeGraph::indexed(&tool.display().to_string(), "p")
}

#[test]
fn a_stopped_run_leaves_the_graph_unindexed() {
    let t = tempfile::tempdir().unwrap();
    let repo = fixture(t.path(), "");
    let diff = diff_of(&repo);
    let ready = format!(
        r#"{{"status":"ready","indexed_at":"2099-01-01T00:00:00Z","root_path":"{}"}}"#,
        repo_root(t.path())
    );
    let g = stand_in(t.path(), &ready, &ready);
    let locks = t.path().join("locks");
    let cancel = Cancel::default();
    cancel.cancel();

    let why = graph::ready(&repo, &diff.merge_base, (&g, &locks), &cancel)
        .err()
        .expect("a stopped run must not become ready");
    assert!(
        matches!(why, GraphError::Cbm(CbmError::Stopped)),
        "expected GraphError::Cbm(CbmError::Stopped), got {why:?}"
    );
    assert!(
        !t.path().join("reindexed").exists(),
        "a stopped run launched index_repository"
    );
    assert!(
        !locks.exists(),
        "a stopped run touched the index lock directory"
    );
}

#[test]
fn a_first_index_is_unsettled() {
    let t = tempfile::tempdir().unwrap();
    let repo = fixture(t.path(), "");
    let diff = diff_of(&repo);
    let after = format!(
        r#"{{"status":"ready","indexed_at":"2099-01-01T00:00:00Z","root_path":"{}"}}"#,
        repo_root(t.path())
    );
    let g = stand_in(t.path(), r#"{"status":"not_found"}"#, &after);
    let locks = t.path().join("locks");
    let r = graph::ready(&repo, &diff.merge_base, (&g, &locks), &Cancel::default()).unwrap();
    assert!(
        r.unsettled,
        "a first index (before == None) must be unsettled"
    );
    let second = graph::ready(&repo, &diff.merge_base, (&g, &locks), &Cancel::default()).unwrap();
    assert!(!second.unsettled, "a repeat with no change is settled");
}

#[test]
fn an_index_that_changed_root_path_at_the_same_timestamp_is_unsettled() {
    let t = tempfile::tempdir().unwrap();
    let repo = fixture(t.path(), "");
    let diff = diff_of(&repo);
    let before = r#"{"status":"ready","indexed_at":"2099-01-01T00:00:00Z","root_path":"/other"}"#;
    let after = format!(
        r#"{{"status":"ready","indexed_at":"2099-01-01T00:00:00Z","root_path":"{}"}}"#,
        repo_root(t.path())
    );
    let g = stand_in(t.path(), before, &after);
    let locks = t.path().join("locks");
    let r = graph::ready(&repo, &diff.merge_base, (&g, &locks), &Cancel::default()).unwrap();
    assert!(r.unsettled, "a root_path change must be unsettled");
    let second = graph::ready(&repo, &diff.merge_base, (&g, &locks), &Cancel::default()).unwrap();
    assert!(
        !second.unsettled,
        "a repeat with the same root_path is settled"
    );
}
