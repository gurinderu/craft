//! Which of the repository's own reviewers the reviewer's allowed list names may run (realm
//! @nick/craft, node #844): one whose agent file the session's project declares under
//! `.claude/agents` and that cannot edit, whatever its description says — the list is the
//! reviewer's explicit choice, not discovery's guess; the report names which check another failed.
//! Where the reviewed repository is not the session's project, one the run itself names is handed
//! out as asked, and one only the list names is a gap.

mod common;

use std::path::{Path, PathBuf};

use common::allowed::{declare, declare_as, finish, start};
use common::{fixture, ids, scout, submit};
use craft_review::step::StartOptions;
use serde_json::{Value, json};

/// Every edit tool taken away: an agent with no `tools` line that cannot edit.
const NO_EDIT: &str = "disallowedTools: Edit, Write, MultiEdit, NotebookEdit";

/// A run over a Rust change in `repo` under `listed`, the session's project `session`, the run
/// naming `named` and widened by `--all-lenses` when `all`: its directory and the step after the
/// scout.
fn run(
    repo: &Path,
    out: &Path,
    (listed, named, all): (&[&str], Option<&str>, bool),
    session: PathBuf,
) -> (PathBuf, Value) {
    let (run, _) = start(repo, out, Some(listed), |o| StartOptions {
        session: Some(session),
        extra_lenses: named.map(str::to_owned),
        all_lenses: all,
        ..o
    });
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    (run, s)
}

fn extras(s: &Value) -> Vec<String> {
    let mut e: Vec<String> = ids(s)
        .into_iter()
        .filter(|id| id.starts_with("extra-"))
        .collect();
    e.sort();
    e
}

#[test]
fn a_listed_reviewer_runs_on_its_agent_file_whatever_its_description_says() {
    let repo = fixture(true);
    declare_as(
        repo.path(),
        "checker",
        &format!("description: Checks the security of a change.\n{NO_EDIT}"),
    );
    let out = tempfile::tempdir().unwrap();
    let session = repo.path().to_path_buf();
    let listed: &[&str] = &["rust:errors", "extra:checker"];
    let (run, s) = run(repo.path(), out.path(), (listed, None, false), session);
    assert_eq!(extras(&s), ["extra-0-checker"], "{s}");
    let (_, report) = finish(&run, s);
    assert!(report.contains("Ran: checker."), "{report}");
}

#[test]
fn a_listed_reviewer_that_can_edit_or_has_no_agent_file_is_a_gap_naming_which() {
    let repo = fixture(true);
    declare_as(
        repo.path(),
        "editor",
        "description: Cold review of a batch.",
    );
    let out = tempfile::tempdir().unwrap();
    let session = repo.path().to_path_buf();
    let listed: &[&str] = &["rust:errors", "extra:editor", "extra:ghost"];
    let (run, s) = run(repo.path(), out.path(), (listed, None, false), session);
    assert!(extras(&s).is_empty(), "{s}");
    let (done, report) = finish(&run, s);
    assert!(
        report.contains("coverage gap: editor -- the agent `editor` can edit files")
            && report.contains("coverage gap: ghost -- no agent file `ghost` under .claude/agents"),
        "{report}"
    );
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
}

#[test]
fn all_lenses_hands_out_a_reviewer_the_run_names_as_asked_and_checks_one_only_the_list_names() {
    let repo = fixture(true);
    declare(repo.path(), "reviewer");
    let out = tempfile::tempdir().unwrap();
    let session = repo.path().to_path_buf();
    let listed: &[&str] = &[
        "rust:errors",
        "extra:reviewer",
        "extra:ghost",
        "extra:other",
    ];
    let named = Some("reviewer, ghost");
    let (run, s) = run(repo.path(), out.path(), (listed, named, true), session);
    // `ghost` has no agent file here, but a plugin or the user's own agents may provide it: the
    // run named it, so `--all-lenses` hands it out as the run would without a list.
    assert_eq!(extras(&s), ["extra-0-reviewer", "extra-1-ghost"], "{s}");
    let (done, report) = finish(&run, s);
    assert!(
        report.contains("coverage gap: other -- no agent file `other` under .claude/agents")
            && !report.contains("coverage gap: ghost"),
        "{report}"
    );
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
}

#[test]
fn discovery_skipped_hands_out_the_run_named_reviewer_and_says_the_list_only_one_not_run() {
    let repo = fixture(true);
    let elsewhere = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let listed: &[&str] = &["rust:errors", "extra:a", "extra:b"];
    let session = elsewhere.path().to_path_buf();
    let (run, s) = run(repo.path(), out.path(), (listed, Some("a"), false), session);
    assert_eq!(extras(&s), ["extra-0-a"], "{s}");
    let (_, report) = finish(&run, s);
    assert!(
        report.contains("Ran: a.")
            && report.contains(
                "coverage gap: b -- not found: discovery skipped: repo is not this session's project"
            ),
        "{report}"
    );
}
