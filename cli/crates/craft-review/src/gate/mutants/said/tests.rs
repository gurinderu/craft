//! What the report says of a plan's runs as read (realm @nick/craft, node #902).

use std::collections::{BTreeMap, BTreeSet};

use super::super::narrow::Tests;
use super::super::plan::{Package, Plan, Run};
use super::super::worker::Came;
use super::{Read, said};
use crate::gate::lines::Lines;

fn package(name: &str, tests: Tests, files: &[&str]) -> Package {
    Package {
        name: name.into(),
        tests,
        files: files.iter().map(|f| (*f).to_owned()).collect(),
        found: 4,
        each_ms: None,
    }
}

fn plan(packages: Vec<Package>, chosen: u32) -> Plan {
    Plan {
        found: 4,
        runs: vec![Run {
            package: packages[0].name.clone(),
            dir: "1".into(),
            chosen,
        }],
        packages,
    }
}

fn line(plan: &Plan, read: &Read, came: &Came) -> (String, bool) {
    let lines = Lines::of(BTreeMap::new());
    let (_, line, short) = said((plan, read), "cli", &lines, Some(came));
    (line.unwrap(), short)
}

fn unit() -> Tests {
    Tests::Unit {
        args: vec!["--bin=craft".into()],
    }
}

#[test]
fn a_changed_file_none_of_whose_mutants_was_tested_is_named_at_its_repository_path() {
    let plan = plan(vec![package("craft", unit(), &["src/a.rs", "src/b.rs"])], 2);
    let read = Read {
        tested: 1,
        caught: 1,
        complete: false,
        files: BTreeSet::from(["src/a.rs".to_owned()]),
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::TimedOut { secs: 600 });
    assert!(
        line.contains("; no mutant of `cli/src/b.rs` was tested"),
        "{line}"
    );
    assert!(!line.contains("`cli/src/a.rs`"), "{line}");
    assert!(
        line.contains("run short: 1 of 4 tested before it was stopped, the rest neither survived nor died (their budget ran out after 600s)"),
        "{line}"
    );
    assert!(
        line.contains("2 of 4 tested — a sample") || line.contains("1 of 4 tested — a sample"),
        "{line}"
    );
    assert!(short, "a run its budget cut is short");
}

#[test]
fn a_package_whose_unit_tests_ran_no_test_says_so_and_a_whole_suite_says_why() {
    let plan = plan(
        vec![
            package("craft", unit(), &["src/a.rs"]),
            package(
                "odd",
                Tests::Whole {
                    why: "its target `w` is of a kind craft does not know (`wasm`)".into(),
                },
                &["src/w.rs"],
            ),
        ],
        4,
    );
    let read = Read {
        tested: 4,
        caught: 4,
        complete: true,
        files: BTreeSet::from(["src/a.rs".to_owned(), "src/w.rs".to_owned()]),
        empty: vec!["craft".into()],
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::Exited { code: Some(0) });
    assert!(
        line.contains("each ran only its own package's unit tests (`craft` --bin=craft)"),
        "{line}"
    );
    assert!(
        line.contains("; `odd`'s mutants ran its whole test suite, its unit tests not told apart: its target `w` is of a kind craft does not know (`wasm`)"),
        "{line}"
    );
    assert!(
        line.contains(
            "; `craft` has no unit test that ran, so each of its mutants survives its unit tests"
        ),
        "{line}"
    );
    assert!(
        !line.contains("a sample") && !line.contains("run short"),
        "{line}"
    );
    assert!(!short);
}

/// Either is enough to say a run short: a run that did not write its end, though the worker exited
/// as it should, or a worker its budget stopped, though every run it started wrote its end.
#[test]
fn a_run_is_short_when_it_did_not_end_or_when_its_worker_was_stopped() {
    let plan = plan(vec![package("craft", unit(), &["src/a.rs"])], 4);
    let read = |complete| Read {
        tested: 1,
        caught: 1,
        complete,
        files: BTreeSet::from(["src/a.rs".to_owned()]),
        ..Read::default()
    };
    for (complete, came) in [
        (false, Came::Exited { code: Some(0) }),
        (true, Came::TimedOut { secs: 600 }),
    ] {
        let (line, short) = line(&plan, &read(complete), &came);
        assert!(
            line.contains(" — run short: 1 of 4 tested"),
            "{came:?}: {line}"
        );
        assert!(short, "{came:?}");
    }
    let (line, short) = line(&plan, &read(true), &Came::Exited { code: Some(0) });
    assert!(!line.contains("run short") && !short, "{line}");
}

#[test]
fn what_cut_a_run_short_is_said_beside_it() {
    let plan = plan(vec![package("craft", unit(), &["src/a.rs"])], 4);
    let read = Read {
        tested: 1,
        caught: 1,
        complete: false,
        files: BTreeSet::from(["src/a.rs".to_owned()]),
        ..Read::default()
    };
    for (came, said) in [
        (
            Came::Broken {
                message: "the copy may still hold one of its mutants".into(),
            },
            " (the copy may still hold one of its mutants)",
        ),
        (Came::Missing, " (cargo-mutants was no longer there)"),
    ] {
        let (line, short) = line(&plan, &read, &came);
        assert!(
            line.ends_with(&format!("the rest neither survived nor died{said}")),
            "{line}"
        );
        assert!(short);
    }
}

#[test]
fn a_package_whose_baseline_failed_is_said_beside_the_ones_that_ran() {
    let plan = plan(vec![package("craft", unit(), &["src/a.rs"])], 4);
    let read = Read {
        tested: 2,
        caught: 2,
        complete: true,
        files: BTreeSet::from(["src/a.rs".to_owned()]),
        failed: vec![("other".into(), "error[E0425]: x".into(), "/r/log".into())],
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::Exited { code: Some(4) });
    assert!(
        line.contains("; the unmutated tree did not build or pass the tests `other`'s mutants run (error[E0425]: x), so none of them was tested; its log: /r/log"),
        "{line}"
    );
    assert!(short, "a package left untested is a shortfall");
}
