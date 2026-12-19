//! A question that failed otherwise than by time is what cut the answer, however the index then
//! failed to be read again; with none, an index not read again leaves the answers unchecked. In
//! neither case is the answer kept for the head (realm @nick/craft, node #89).

use std::time::{Duration, Instant};

use super::metrics::graph_metrics;
use super::{GraphError, Ready, graph_callers};
use crate::consumers::answer::Answer;
use crate::consumers::cbm::{Cbm, CbmError, Index};
use crate::consumers::symbols::Symbol;
use crate::gate::lines::Lines;
use crate::gate::tests::exe;

/// The columns of the metrics question as codebase-memory-mcp 0.12.1 names them (node #613).
pub(super) const COLS: &str = r#"["f.name","f.start_line","f.end_line","f.cognitive","f.complexity","f.loop_depth","f.transitive_loop_depth","f.param_count","f.linear_scan_in_loop","f.alloc_in_loop","f.recursion_in_loop","f.unguarded_recursion"]"#;

/// A graph whose first two questions answer and every later one runs `later`, and whose index,
/// read again, runs `index`, its questions given `limit` each and 6 s in all.
fn ready(t: &std::path::Path, ran: (&str, &str), limit: Duration) -> Ready {
    ready_after(t, 2, ran, limit)
}

/// [`ready`], its first `answered` questions answering.
pub(super) fn ready_after(
    t: &std::path::Path,
    answered: u32,
    (later, index): (&str, &str),
    limit: Duration,
) -> Ready {
    let tool = t.join("cbm");
    let count = t.join("asked");
    let script = format!(
        "#!/bin/sh\ncase \"$3\" in\n index_status) {index};;\n *) echo x >> '{0}'; [ \"$(wc -l < '{0}')\" -le {answered} ] || {{ {later}; }}; echo '{{\"columns\":{COLS},\"rows\":[]}}';;\nesac\n",
        count.display()
    );
    exe::write_executable(&tool, &script).unwrap();
    Ready {
        cbm: Cbm {
            timeout: limit,
            ..Cbm::new(&tool.display().to_string())
        },
        project: "p".into(),
        index: Index::default(),
        deadline: Instant::now() + Duration::from_secs(6),
        unsettled: false,
    }
}

/// A later question fails; the index, read again, does not answer within the time left.
const FAILS: (&str, &str) = ("exit 1", "sleep 20");
/// A later question runs past its limit; the index, read again, fails.
const SLOW: (&str, &str) = ("sleep 3", "exit 1");
/// One question's limit when it is not the one tried.
const LIMIT: Duration = Duration::from_secs(30);

fn two_symbols() -> [Symbol; 2] {
    let symbol = |name: &str| Symbol {
        name: name.into(),
        file: "src/a.rs".into(),
        line: 1,
    };
    [symbol("one"), symbol("two")]
}

/// Fails unless `why` is the graph's own failure, not the index's time running out.
#[track_caller]
fn the_question_s(why: &GraphError) {
    assert!(matches!(why, GraphError::Cbm(CbmError::Graph(_))), "{why}");
}

#[test]
fn a_later_symbol_s_failure_stands_over_an_index_not_read_again_in_time() {
    let t = tempfile::tempdir().unwrap();
    let r = ready(t.path(), FAILS, LIMIT);
    let why = graph_callers(&r, &two_symbols(), Duration::ZERO).unwrap_err();
    the_question_s(&why);
}

/// Fails unless `why` says the index was not read again after the questions.
#[track_caller]
fn unchecked(why: &GraphError) {
    assert!(matches!(why, GraphError::Unchecked { .. }), "{why}");
}

#[test]
fn an_index_that_failed_to_be_read_again_stands_over_a_later_symbol_s_time() {
    let t = tempfile::tempdir().unwrap();
    let r = ready(t.path(), SLOW, Duration::from_secs(1));
    let why = graph_callers(&r, &two_symbols(), Duration::ZERO).unwrap_err();
    unchecked(&why);
}

/// Every question answers; the index, read again, does not answer within the time left.
const ANSWERED: (&str, &str) = (":", "sleep 20");

#[test]
fn whole_callers_whose_index_is_not_read_again_in_time_are_not_kept() {
    let t = tempfile::tempdir().unwrap();
    let r = ready(t.path(), ANSWERED, LIMIT);
    let changed = Lines::parse("");
    let (answer, lasts) = Answer::of(Ok(r), &two_symbols(), &changed, false);
    assert!(
        answer.skipped.contains("could not be read again"),
        "{answer:?}"
    );
    assert!(!lasts, "kept unchecked callers");
}

fn files(names: &[&str]) -> Lines {
    let diff: String = names
        .iter()
        .map(|f| format!("diff --git a/{f} b/{f}\n--- a/{f}\n+++ b/{f}\n@@ -0,0 +1 @@\n+a\n"))
        .collect();
    Lines::parse(&diff)
}

#[test]
fn whole_numbers_whose_index_is_not_read_again_in_time_are_not_kept() {
    let t = tempfile::tempdir().unwrap();
    let r = ready(t.path(), ANSWERED, LIMIT);
    let (answer, lasts) = Answer::of(Ok(r), &[], &files(&["src/a.rs"]), true);
    assert!(
        answer.metrics_failed.contains("could not be read again"),
        "{answer:?}"
    );
    assert!(!lasts, "kept unchecked numbers");
}

#[test]
fn a_later_file_s_failure_stands_over_an_index_not_read_again_in_time() {
    let t = tempfile::tempdir().unwrap();
    let changed = files(&["src/a.rs", "src/b.rs", "src/c.rs"]);
    let why = graph_metrics(&ready(t.path(), FAILS, LIMIT), &changed).unwrap_err();
    the_question_s(&why);
}

#[test]
fn a_failed_probe_for_numbers_stands_over_an_index_not_read_again_in_time() {
    let t = tempfile::tempdir().unwrap();
    // Two files answer no function; the probe, the third question, fails.
    let changed = files(&["src/a.rs", "src/b.rs"]);
    let why = graph_metrics(&ready(t.path(), FAILS, LIMIT), &changed).unwrap_err();
    the_question_s(&why);
}

#[test]
fn an_index_that_failed_to_be_read_again_stands_over_a_later_file_s_time() {
    let t = tempfile::tempdir().unwrap();
    let changed = files(&["src/a.rs", "src/b.rs", "src/c.rs"]);
    let why = graph_metrics(&ready(t.path(), SLOW, Duration::from_secs(1)), &changed).unwrap_err();
    unchecked(&why);
}

#[test]
fn an_index_that_failed_to_be_read_again_stands_over_a_probe_s_time() {
    let t = tempfile::tempdir().unwrap();
    // Two files answer no function; the probe, the third question, times out.
    let changed = files(&["src/a.rs", "src/b.rs"]);
    let why = graph_metrics(&ready(t.path(), SLOW, Duration::from_secs(1)), &changed).unwrap_err();
    unchecked(&why);
}
