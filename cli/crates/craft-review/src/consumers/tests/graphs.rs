//! The reviewer's profile names the code graph; the probe finds the project or says why not, and
//! what it says names the step that records a graph once indexed.

use std::process::Command;

use super::index::stand_in;
use super::{fixture, graph, repo_root};
use crate::consumers::cbm::{self, Cbm};
use crate::consumers::graph_of;
use crate::project::{self, CodeGraph, GraphState, ProjectProfile};

#[test]
fn the_profile_s_graph_is_read_and_an_unusable_one_is_named() {
    let t = tempfile::tempdir().unwrap();
    let repo = fixture(t.path(), "");
    let projects = t.path().join("projects");
    let why = graph_of(Some(&projects), &repo).unwrap_err().to_string();
    assert!(
        why.contains("`craft init --propose` checks for one"),
        "{why}"
    );
    let (path, common) = project::profile_path(&projects, &repo).unwrap();
    let mut p = ProjectProfile::new(common, Vec::new(), Vec::new()).unwrap();
    p.code_graph = Some(CodeGraph {
        tool: cbm::TOOL.into(),
        state: GraphState::Unavailable {
            note: "codebase-memory-mcp could not run".into(),
        },
    });
    project::save(&path, &p).unwrap();
    let why = graph_of(Some(&projects), &repo).unwrap_err().to_string();
    assert!(why.contains("could not run"), "{why}");
    assert!(why.contains("record it with `craft init --write`"), "{why}");
    p.code_graph = Some(graph(t.path(), "x"));
    project::save(&path, &p).unwrap();
    assert_eq!(
        graph_of(Some(&projects), &repo).unwrap().project(),
        Some("p")
    );
}

#[test]
fn the_probe_finds_the_project_by_root_or_says_the_graph_is_not_there() {
    let t = tempfile::tempdir().unwrap();
    let g = graph(t.path(), "x");
    let found = cbm::probe(&g.tool, &["/elsewhere".into(), "/r".into()], Err("unnamed"));
    assert_eq!(found.project(), Some("p"));
    let unnamed = cbm::probe(&g.tool, &["/elsewhere".into()], Err("git failed"));
    assert!(
        matches!(&unnamed.state, GraphState::Unindexed { note } if note == "no project indexes /elsewhere, and craft's own project could not be named (git failed)"),
        "{unnamed:?}"
    );
    let unindexed = cbm::probe(&g.tool, &["/elsewhere".into()], Ok("craft-review-x"));
    assert!(
        matches!(&unindexed.state, GraphState::Unindexed { note } if note.contains("no project indexes /elsewhere nor is named craft-review-x")),
        "{unindexed:?}"
    );
    let says = cbm::said(&unindexed, None);
    assert!(
        says.contains("indexes no project of this repository yet")
            && says.contains("a review indexes the checkout it reads itself"),
        "{says}"
    );
    assert!(!says.contains("warmup"), "{says}");
    let missing = cbm::probe(
        &t.path().join("none").display().to_string(),
        &[],
        Err("unnamed"),
    );
    assert!(
        matches!(&missing.state, GraphState::Unavailable { note } if note.contains("could not run")),
        "{missing:?}"
    );
    let index = Cbm::new(&g.tool)
        .index(
            "p",
            std::time::Instant::now() + std::time::Duration::from_secs(600),
        )
        .unwrap();
    let root = repo_root(t.path());
    assert_eq!(
        (index.at.as_str(), index.root.as_str()),
        ("x", root.as_str())
    );
}

#[test]
fn craft_s_own_project_is_found_by_name_and_said_as_craft_s_own() {
    let t = tempfile::tempdir().unwrap();
    let g = graph(t.path(), "x");
    let found = cbm::probe(&g.tool, &["/elsewhere".into()], Ok("p"));
    assert_eq!(found.project(), Some("p"));
    let says = cbm::said(&found, Some("p"));
    assert!(
        says.contains("indexes this repository as p, craft's own project")
            && !says.contains("leaves alone"),
        "{says}"
    );
    let says = cbm::said(&found, Some("craft-review-x"));
    assert!(says.contains("as p, which a review leaves alone"), "{says}");
}

#[test]
fn craft_s_own_project_is_listed_by_name_after_one_at_a_root_or_past_a_cut() {
    let t = tempfile::tempdir().unwrap();
    let own = Some("craft-review-repo-0123456789ab");
    let at_wt = r#"{"name":"craft-review-repo-0123456789ab","root_path":"/wt"}"#;
    let paged = |last: &str| {
        format!(
            r#"case "$4" in *'"offset":0'*) echo '{{"has_more":true,"projects":[{at_wt}]}}';; *) echo '{{"has_more":false,"projects":[{last}]}}';; esac"#
        )
    };
    let g = stand_in(t.path(), "", &paged(r#"{"name":"other","root_path":"/x"}"#));
    let cbm = Cbm::new(&g.tool);
    assert_eq!(cbm.project_of(&["/r".into()], own).unwrap().as_deref(), own);
    assert_eq!(cbm.project_of(&["/r".into()], None).unwrap(), None);
    let g = stand_in(t.path(), "", &paged(r#"{"name":"mine","root_path":"/r"}"#));
    let at_root = Cbm::new(&g.tool).project_of(&["/r".into()], own).unwrap();
    assert_eq!(at_root.as_deref(), Some("mine"));
    let endless = format!(r#"echo '{{"has_more":true,"projects":[{at_wt}]}}'"#);
    let g = stand_in(t.path(), "", &endless);
    let cut = Cbm::new(&g.tool).project_of(&["/r".into()], own).unwrap();
    assert_eq!(cut.as_deref(), own);
    let endless = r#"echo '{"has_more":true,"projects":[{"name":"other","root_path":"/x"}]}'"#;
    let g = stand_in(t.path(), "", endless);
    let why = Cbm::new(&g.tool)
        .project_of(&["/r".into()], own)
        .unwrap_err();
    assert!(why.to_string().contains("cut after 20 projects"), "{why}");
}

#[test]
fn a_directory_outside_any_repository_says_craft_s_own_project_could_not_be_named() {
    let t = tempfile::tempdir().unwrap();
    let g = graph(t.path(), "x");
    let outside = t.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let why = crate::consumers::craft_project(&outside)
        .unwrap_err()
        .to_string();
    assert!(
        why.starts_with("the repository's shared git directory could not be read: "),
        "{why}"
    );
    let (graph, _) = cbm::look(&g.tool, &outside);
    assert!(
        matches!(&graph.state, GraphState::Unindexed { note } if note.contains(&format!("craft's own project could not be named ({why})"))),
        "{graph:?}"
    );
}

#[test]
fn a_linked_worktree_s_roots_are_its_top_level_and_its_main_checkout_once_each() {
    let t = tempfile::tempdir().unwrap();
    let repo = fixture(t.path(), "");
    let wt = t.path().join("wt");
    let ok = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["worktree", "add", "-q", "--detach"])
        .arg(&wt)
        .status()
        .unwrap();
    assert!(ok.success());
    let main = repo_root(t.path());
    let top = wt.canonicalize().unwrap().display().to_string();
    assert_eq!(cbm::roots_of(&wt), vec![top, main.clone()]);
    assert_eq!(cbm::roots_of(&repo), vec![main]);
}
