//! A review of a linked worktree indexes and asks the very project `craft init` looks for from the
//! main checkout (realm @nick/craft, node #640): the stand-in graph knows that project alone.

use std::path::Path;

use super::reindex::{INDEXED, ROW, reindexed};
use super::{diff_of, fixture, git};
use crate::consumers::{GRAPH, NAME_SEARCH, build, craft_project};
use crate::gate::tests::exe;
use crate::project::CodeGraph;

/// A stand-in graph that knows only `own`, rooted at `top`: `index_status` and `query_graph` of
/// any other project fail as the graph's own "not found" does; each such call is logged.
fn knowing_only(t: &Path, own: &str, top: &str) -> CodeGraph {
    let tool = t.join("cbm");
    let asked = t.join("asked");
    let missing = r#"echo '{"error":"project not found or not indexed"}'; exit 1"#;
    let script = format!(
        "#!/bin/sh\ncase \"$3\" in\n index_repository) echo \"$4\" >> {log}; {INDEXED};;\n index_status) echo \"$4\" >> {asked}; case \"$4\" in *'\"project\":\"{own}\"'*) echo '{{\"status\":\"ready\",\"indexed_at\":\"2099-01-01T00:00:00Z\",\"root_path\":\"{top}\"}}';; *) {missing};; esac;;\n query_graph) echo \"$4\" >> {asked}; case \"$4\" in *'\"project\":\"{own}\"'*) case \"$4\" in *k8s_rule_to_api*) echo '{{\"rows\":[{ROW}]}}';; *) echo '{{\"rows\":[]}}';; esac;; *) {missing};; esac;;\n list_projects) echo '{{\"projects\":[]}}';;\nesac\n",
        log = t.join("reindexed").display(),
        asked = asked.display(),
    );
    exe::write_executable(&tool, &script).unwrap();
    CodeGraph::indexed(&tool.display().to_string(), "p")
}

#[test]
fn a_review_of_a_linked_worktree_indexes_and_asks_the_project_init_names_from_the_main_checkout() {
    let t = tempfile::tempdir().unwrap();
    let repo = fixture(t.path(), "");
    let wt = t.path().join("wt");
    let wt_arg = wt.display().to_string();
    git(&repo, &["worktree", "add", "-q", "--detach", &wt_arg]);
    let top = wt.canonicalize().unwrap().display().to_string();
    // What `craft init` looks for when run in the main checkout.
    let init_looks_for = craft_project(&repo).unwrap();
    let g = knowing_only(t.path(), &init_looks_for, &top);
    let c = build(&wt, &diff_of(&wt), Ok(g));
    let log = reindexed(t.path());
    assert!(
        log.contains(&format!(r#""repo_path":"{top}""#))
            && log.contains(&format!(r#""name":"{init_looks_for}""#)),
        "{log}"
    );
    let asked = std::fs::read_to_string(t.path().join("asked")).unwrap();
    let named = format!(r#""project":"{init_looks_for}""#);
    // Its index read at least once, and its callers asked.
    assert!(
        asked.lines().any(|l| l.contains(r#""verbose":true"#))
            && asked.lines().any(|l| l.contains("CALLS")),
        "{asked}"
    );
    assert!(asked.lines().all(|l| l.contains(&named)), "{asked}");
    assert_eq!(c.sources, vec![NAME_SEARCH, GRAPH], "{}", c.graph_skipped);
}
