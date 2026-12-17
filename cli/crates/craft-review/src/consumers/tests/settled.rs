//! The graph's budget for its questions counts from when its index is ready, and a run tells
//! whether it found the index ready as it stood or had to bring it there — or waited for another
//! review's index, or finds one indexing when its answers are read (realm @nick/craft, node #89):
//! only a time-cut answer of an index left as it stood, by this run and others, is kept.

use std::path::Path;
use std::time::Duration;

use super::{fixture, repo_root};
use crate::cancel::Cancel;
use crate::consumers::answer::Answer;
use crate::consumers::graph::{self, Ready};
use crate::consumers::symbols::Symbol;
use crate::gate::lines::Lines;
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

/// The index lock of craft's project for the fixture's repository under `t`'s locks, as another
/// review holding it makes it.
fn index_lock(t: &Path) -> std::path::PathBuf {
    let project = graph::craft_project(&t.join("repo")).unwrap();
    t.join("locks").join(format!("{project}.lock"))
}

/// Holds the index lock of `t` as another review, for `held` from now.
fn another_indexes(t: &Path, held: Duration) -> std::thread::JoinHandle<()> {
    let lock = index_lock(t);
    std::fs::create_dir_all(&lock).unwrap();
    std::fs::write(lock.join("owner"), "another").unwrap();
    std::thread::spawn(move || {
        std::thread::sleep(held);
        std::fs::remove_dir_all(lock).unwrap();
    })
}

/// Whether `r`'s answer, its questions cut by the time (3 s left: less than the share kept for
/// reading the index again, so none is asked), may be kept.
fn time_cut_kept(r: Ready) -> bool {
    let found = [Symbol {
        name: "k8s_rule_to_api".into(),
        file: "src/lib.rs".into(),
        line: 1,
    }];
    let changed = Lines::parse(
        "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -0,0 +1 @@\n+a\n",
    );
    let (answer, kept) = Answer::of(
        Ok(r.with_left(Duration::from_secs(3))),
        &found,
        &changed,
        true,
    );
    assert!(!answer.skipped.is_empty(), "{answer:?}");
    kept
}

#[test]
fn a_run_that_waited_for_another_review_s_index_is_unsettled_and_keeps_no_time_cut_answer() {
    let t = tempfile::tempdir().unwrap();
    fixture(t.path(), "");
    let g = indexing(t.path(), 0, false);
    assert!(time_cut_kept(ready(t.path(), &g)), "nothing kept at all");
    let other = another_indexes(t.path(), Duration::from_millis(800));
    let r = ready(t.path(), &g);
    other.join().unwrap();
    assert!(
        r.unsettled,
        "the wait for another review's index was not counted"
    );
    assert!(
        !time_cut_kept(r),
        "kept a time cut after waiting for another index"
    );
}

#[test]
fn another_review_indexing_when_the_answers_are_read_keeps_no_time_cut_answer() {
    let t = tempfile::tempdir().unwrap();
    fixture(t.path(), "");
    let g = indexing(t.path(), 0, false);
    let r = ready(t.path(), &g);
    assert!(!r.unsettled);
    let lock = index_lock(t.path());
    std::fs::create_dir_all(&lock).unwrap();
    std::fs::write(lock.join("owner"), "another").unwrap();
    assert!(
        !time_cut_kept(r),
        "kept a time cut while another review indexed"
    );
    std::fs::remove_dir_all(&lock).unwrap();
    assert!(time_cut_kept(ready(t.path(), &g)), "nothing kept at all");
}
