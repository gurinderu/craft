//! A first question the time cut is checked against the index read again too: an index that
//! cannot be read again, or moved, leaves an answer no later run takes; one read again as it was
//! leaves the time cut, kept (realm @nick/craft, node #89).

use std::time::Duration;

use super::metrics::graph_metrics;
use super::recheck_tests::ready_after;
use super::{GraphError, graph_callers};
use crate::consumers::answer::Answer;
use crate::consumers::symbols::Symbol;
use crate::gate::lines::Lines;

/// Every question runs past its 1 s limit; the index, read again, runs `index`.
fn slow(t: &std::path::Path, index: &str) -> super::Ready {
    ready_after(t, 0, ("sleep 3", index), Duration::from_secs(1))
}

/// The index read again fails.
const FAILS: &str = "exit 1";
/// The index read again names another time than the one asked.
const MOVED: &str = r#"echo '{"status":"ready","indexed_at":"2099-01-02T00:00:00Z"}'"#;
/// The index read again is the one asked.
const SAME: &str = r#"echo '{"status":"ready"}'"#;

/// Fails unless `why` is the time running out, the index read again as it was.
#[track_caller]
fn by_time(why: &GraphError) {
    let timed =
        matches!(why, GraphError::Spent { .. }) || matches!(why, GraphError::Cbm(e) if e.of_time());
    assert!(timed, "{why}");
}

fn one_symbol() -> [Symbol; 1] {
    [Symbol {
        name: "one".into(),
        file: "src/a.rs".into(),
        line: 1,
    }]
}

fn one_file() -> Lines {
    Lines::parse(
        "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -0,0 +1 @@\n+a\n",
    )
}

#[test]
fn a_first_symbol_the_time_cut_is_checked_against_the_index_read_again() {
    let t = tempfile::tempdir().unwrap();
    let why = graph_callers(&slow(t.path(), FAILS), &one_symbol(), Duration::ZERO).unwrap_err();
    assert!(matches!(why, GraphError::Unchecked { .. }), "{why}");
    let t = tempfile::tempdir().unwrap();
    let why = graph_callers(&slow(t.path(), MOVED), &one_symbol(), Duration::ZERO).unwrap_err();
    assert!(matches!(why, GraphError::Moved { .. }), "{why}");
    let t = tempfile::tempdir().unwrap();
    let why = graph_callers(&slow(t.path(), SAME), &one_symbol(), Duration::ZERO).unwrap_err();
    by_time(&why);
}

#[test]
fn a_first_file_the_time_cut_is_checked_against_the_index_read_again() {
    let t = tempfile::tempdir().unwrap();
    let why = graph_metrics(&slow(t.path(), FAILS), &one_file()).unwrap_err();
    assert!(matches!(why, GraphError::Unchecked { .. }), "{why}");
    let t = tempfile::tempdir().unwrap();
    let why = graph_metrics(&slow(t.path(), MOVED), &one_file()).unwrap_err();
    assert!(matches!(why, GraphError::Moved { .. }), "{why}");
    let t = tempfile::tempdir().unwrap();
    let why = graph_metrics(&slow(t.path(), SAME), &one_file()).unwrap_err();
    by_time(&why);
}

#[test]
fn a_first_question_cut_by_time_is_kept_only_when_its_index_is_read_again_as_it_was() {
    for (index, kept) in [(FAILS, false), (MOVED, false), (SAME, true)] {
        let t = tempfile::tempdir().unwrap();
        let (one, callers) =
            Answer::of(Ok(slow(t.path(), index)), &one_symbol(), &one_file(), false);
        assert_eq!(callers, kept, "callers, index: {index}");
        assert!(one.again, "callers, none is kept yet, index: {index}");
        let t = tempfile::tempdir().unwrap();
        let (one, numbers) = Answer::of(Ok(slow(t.path(), index)), &[], &one_file(), true);
        assert_eq!(numbers, kept, "numbers, index: {index}");
        assert!(one.again, "numbers, none is kept yet, index: {index}");
    }
}

#[test]
fn a_later_question_cut_by_time_is_kept_only_when_the_index_was_settled() {
    let two_symbols = [
        Symbol {
            name: "one".into(),
            file: "src/a.rs".into(),
            line: 1,
        },
        Symbol {
            name: "two".into(),
            file: "src/a.rs".into(),
            line: 2,
        },
    ];
    let two_files = Lines::parse(
        "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -0,0 +1 @@\n+a\n\
         diff --git a/src/b.rs b/src/b.rs\n--- a/src/b.rs\n+++ b/src/b.rs\n@@ -0,0 +1 @@\n+b\n",
    );
    for (unsettled, kept) in [(false, true), (true, false)] {
        // Callers: first symbol answers (2 queries), second hits the time limit (`Asked.failed`).
        let t = tempfile::tempdir().unwrap();
        let mut r = ready_after(t.path(), 2, ("sleep 3", SAME), Duration::from_secs(1));
        r.unsettled = unsettled;
        let (answer, lasts) = Answer::of(Ok(r), &two_symbols, &Lines::parse(""), false);
        assert!(answer.skipped.is_empty(), "{answer:?}");
        assert!(
            !answer.callers.as_ref().unwrap().unasked.is_empty(),
            "{answer:?}"
        );
        assert_eq!(lasts, kept, "callers, unsettled: {unsettled}");
        assert!(answer.again, "none is kept yet, unsettled: {unsettled}");

        // Metrics: first file answers (1 query), second hits the time limit (`Read.failed`).
        let t = tempfile::tempdir().unwrap();
        let mut r = ready_after(t.path(), 1, ("sleep 3", SAME), Duration::from_secs(1));
        r.unsettled = unsettled;
        let (answer, lasts) = Answer::of(Ok(r), &[], &two_files, true);
        assert!(answer.metrics_failed.is_empty(), "{answer:?}");
        assert!(
            !answer.read.as_ref().unwrap().unread.is_empty(),
            "{answer:?}"
        );
        assert_eq!(lasts, kept, "metrics, unsettled: {unsettled}");
        assert!(answer.again, "none is kept yet, unsettled: {unsettled}");
    }
}
