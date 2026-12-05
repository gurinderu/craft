//! Outside any repository craft's own project cannot be named: `craft init` says why, in git's
//! own words, and names no empty root (realm @nick/craft, node #640).

use super::graph;
use crate::consumers::cbm;
use crate::project::GraphState;

#[test]
fn a_directory_outside_any_repository_says_craft_s_own_project_could_not_be_named() {
    let t = tempfile::tempdir().unwrap();
    let g = graph(t.path(), "x");
    // A `.git` file naming no repository stops git there, whatever the directories above hold.
    let outside = t.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let nowhere = t.path().join("nowhere");
    std::fs::write(
        outside.join(".git"),
        format!("gitdir: {}\n", nowhere.display()),
    )
    .unwrap();
    let why = crate::consumers::craft_project(&outside)
        .unwrap_err()
        .to_string();
    // git's own words differ between versions ("not a git repository", "gitfile does not point
    // to a valid repository"): only that its `fatal:` line follows ours is held.
    assert!(
        why.starts_with("the repository's shared git directory could not be read: git rev-parse")
            && why.contains(" failed: fatal: "),
        "{why}"
    );
    let (graph, _) = cbm::look(&g.tool, &outside);
    let want = format!(
        "no root of this repository could be read, and craft's own project could not be named \
         ({why})"
    );
    assert!(
        matches!(&graph.state, GraphState::Unindexed { note } if *note == want),
        "{graph:?}"
    );
    let named = cbm::probe(&g.tool, &[], Ok("craft-review-x"));
    assert!(
        matches!(&named.state, GraphState::Unindexed { note } if note == "no root of this repository could be read, and no project is named craft-review-x"),
        "{named:?}"
    );
}
