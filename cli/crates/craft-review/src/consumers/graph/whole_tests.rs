//! The whole project's graph as an audit reads it: both questions' rows, a failed one said apart,
//! an index that moved while they were asked refused whole, a test file told by any language's
//! naming.

use std::path::Path;

use super::{is_test_file, read_whole};
use crate::cancel::Cancel;
use crate::consumers::tests::{fixture, repo_root};
use crate::gate::tests::exe;
use crate::project::CodeGraph;

/// A stand-in graph ready at the fixture's root, answering the functions question with
/// `defined` and the calls question with `calls` (shell: what each prints), its status carrying
/// `lists` (JSON members, each led by a comma) beside its readiness; with `moves`, its index reads
/// as another run's once a question was asked.
fn stand_in(t: &Path, (defined, calls): (&str, &str), lists: &str, moves: bool) -> CodeGraph {
    let tool = t.join("cbm");
    let marker = t.join("asked");
    let at = |day: u8| {
        format!(
            r#"{{"status":"ready","indexed_at":"2099-01-0{day}T00:00:00Z","root_path":"{}"{lists}}}"#,
            repo_root(t)
        )
    };
    let status = if moves {
        format!(
            "if [ -e '{}' ]; then echo '{}'; else echo '{}'; fi",
            marker.display(),
            at(2),
            at(1)
        )
    } else {
        format!("echo '{}'", at(1))
    };
    let script = format!(
        "#!/bin/sh\ncase \"$3\" in\n index_repository) echo '{{\"status\":\"indexed\"}}';;\n index_status) {status};;\n list_projects) true;;\n query_graph) touch '{m}'; case \"$4\" in *CALLS*) {calls};; *) {defined};; esac;;\nesac\n",
        m = marker.display()
    );
    exe::write_executable(&tool, &script).unwrap();
    CodeGraph::indexed(&tool.display().to_string(), "p")
}

fn read(t: &Path, defined: &str, calls: &str, moves: bool) -> Result<super::Whole, String> {
    read_listing(t, (defined, calls), "", moves)
}

fn read_listing(
    t: &Path,
    questions: (&str, &str),
    lists: &str,
    moves: bool,
) -> Result<super::Whole, String> {
    let repo = fixture(t, "");
    let g = stand_in(t, questions, lists, moves);
    let locks = t.join("locks");
    read_whole(&repo, (&g, &locks), &Cancel::default()).map_err(|e| e.to_string())
}

#[test]
fn both_questions_are_read_their_odd_rows_counted_and_a_cut_said() {
    let t = tempfile::tempdir().unwrap();
    let w = read(
        t.path(),
        r#"echo '{"rows":[["a","src/lib.rs","1"],["b","src/lib.rs","x"]]}'"#,
        r#"echo '{"has_more":true,"rows":[["a","src/lib.rs","1","src/uses.rs","2"]]}'"#,
        false,
    )
    .unwrap();
    let defined = w.defined.unwrap();
    assert_eq!(
        (defined.rows.len(), defined.unreadable, defined.cut),
        (1, 1, false)
    );
    let calls = w.calls.unwrap();
    assert_eq!((calls.rows.len(), calls.cut), (1, true));
    assert_eq!(calls.rows[0].caller_file, "src/uses.rs");
}

#[test]
fn a_question_that_fails_says_why_and_leaves_the_other_read() {
    let t = tempfile::tempdir().unwrap();
    let w = read(
        t.path(),
        r#"echo '{"rows":[]}'"#,
        r#"echo '{"error":"boom"}'"#,
        false,
    )
    .unwrap();
    assert!(w.defined.unwrap().rows.is_empty());
    assert_eq!(w.calls.unwrap_err(), "query_graph: boom");
}

#[test]
fn an_index_that_moved_while_it_was_asked_gives_nothing() {
    let t = tempfile::tempdir().unwrap();
    let rows = r#"echo '{"rows":[]}'"#;
    let why = read(t.path(), rows, rows, true).unwrap_err();
    assert!(
        why.contains("changed while the whole project's functions"),
        "{why}"
    );
}

#[test]
fn the_files_the_index_left_out_are_carried_and_a_cut_list_said() {
    let rows = r#"echo '{"rows":[]}'"#;
    let lists = r#","not_indexed":{"files":["a.rs"],"dirs":["gen/"]},"skipped":{"files":["b.rs"]}"#;
    let t = tempfile::tempdir().unwrap();
    let w = read_listing(t.path(), (rows, rows), lists, false).unwrap();
    assert_eq!(w.unindexed, vec!["a.rs", "gen/", "b.rs"]);
    assert!(!w.unindexed_cut);
    let cut = r#","not_indexed":{"files":["a.rs"],"dirs":[],"truncated":true}"#;
    let t = tempfile::tempdir().unwrap();
    let w = read_listing(t.path(), (rows, rows), cut, false).unwrap();
    assert_eq!(w.unindexed, vec!["a.rs"]);
    assert!(w.unindexed_cut, "a list the index cut is said cut");
}

#[test]
fn a_test_file_is_told_by_any_language_and_by_cargo_layout() {
    for p in [
        "tests/a.rs",
        "src/a_tests.rs",
        "web/app.test.ts",
        "pkg/x_test.go",
        "test_x.py",
    ] {
        assert!(is_test_file(p), "{p}");
    }
    for p in ["src/lib.rs", "web/app.ts", "contest.py"] {
        assert!(!is_test_file(p), "{p}");
    }
}
