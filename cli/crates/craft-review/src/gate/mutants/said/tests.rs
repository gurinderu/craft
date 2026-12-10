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
        !line.contains("a sample"),
        "the first run was cut before any sample was taken: {line}"
    );
    assert!(short, "a run its budget cut is short");
}

/// A plan of `packages` whose runs gave `chosen`, each to the first package, out of `found`.
fn plan_of(packages: Vec<Package>, chosen: &[u32], found: u32) -> Plan {
    Plan {
        found,
        runs: chosen
            .iter()
            .enumerate()
            .map(|(i, &chosen)| Run {
                package: packages[0].name.clone(),
                dir: (i + 1).to_string(),
                chosen,
            })
            .collect(),
        packages,
    }
}

/// The sample's count is what was tested, not what was chosen: a sample whose second run was cut.
#[test]
fn a_sample_the_budget_took_says_how_many_were_tested_not_how_many_were_chosen() {
    let mut p = package("craft", unit(), &["src/a.rs", "src/b.rs"]);
    p.found = 6;
    p.each_ms = Some(20_000);
    let plan = plan_of(vec![p], &[2, 2], 6);
    let read = Read {
        tested: 3,
        caught: 3,
        complete: false,
        files: BTreeSet::from(["src/a.rs".to_owned(), "src/b.rs".to_owned()]),
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::TimedOut { secs: 600 });
    assert!(
        line.contains("; 3 of 6 tested — a sample, as they do not all fit the budget"),
        "{line}"
    );
    assert!(line.contains("run short: 3 of 6 tested"), "{line}");
    assert!(short);
}

/// A package whose baseline failed has no more mutants planned: the budget did not leave them out.
#[test]
fn mutants_a_failed_baseline_left_unplanned_are_not_called_a_sample_of_the_budget() {
    let mut craft = package("craft", unit(), &["src/a.rs", "src/b.rs"]);
    let mut other = package("other", unit(), &["src/o.rs"]);
    (craft.found, other.found) = (2, 2);
    let plan = plan(vec![craft, other], 2);
    let read = Read {
        tested: 2,
        caught: 2,
        complete: true,
        files: BTreeSet::from(["src/a.rs".to_owned(), "src/b.rs".to_owned()]),
        failed: vec![("other".into(), "error[E0425]: x".into(), "/r/log".into())],
        ..Read::default()
    };
    let (line, _) = line(&plan, &read, &Came::Exited { code: Some(4) });
    assert!(!line.contains("a sample"), "{line}");
    assert!(
        line.contains("`other`'s mutants run (error[E0425]: x)"),
        "{line}"
    );
}

/// One package sampled beside another whose baseline failed: the sample counts the first's mutants
/// alone, the failed one's said where its baseline is, never as left out by the budget.
#[test]
fn a_sample_beside_a_failed_baseline_counts_only_the_sampled_packages_mutants() {
    let mut craft = package("craft", unit(), &["src/a.rs", "src/b.rs"]);
    let mut other = package("other", unit(), &["src/o.rs"]);
    (craft.found, other.found) = (10, 5);
    craft.each_ms = Some(20_000);
    let run = |package: &str, dir: &str, chosen| Run {
        package: package.into(),
        dir: dir.into(),
        chosen,
    };
    let plan = Plan {
        found: 15,
        runs: vec![
            run("craft", "1", 2),
            run("other", "2", 1),
            run("craft", "3", 2),
        ],
        packages: vec![craft, other],
    };
    let read = Read {
        tested: 4,
        caught: 4,
        complete: true,
        files: BTreeSet::from(["src/a.rs".to_owned(), "src/b.rs".to_owned()]),
        failed: vec![("other".into(), "error[E0425]: x".into(), "/r/log".into())],
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::Exited { code: Some(0) });
    assert!(
        line.contains("; 4 of 10 tested — a sample, as they do not all fit the budget"),
        "{line}"
    );
    assert!(!line.contains("of 15 tested — a sample"), "{line}");
    assert!(
        line.contains("`other`'s mutants run (error[E0425]: x)"),
        "{line}"
    );
    assert!(short);
}

/// A sampled run cut short beside a failed baseline: neither the sample nor the cut counts the
/// failed package's mutants, so the line holds one total.
#[test]
fn a_cut_sample_beside_a_failed_baseline_counts_one_total_without_its_mutants() {
    let mut craft = package("craft", unit(), &["src/a.rs", "src/b.rs"]);
    let mut other = package("other", unit(), &["src/o.rs"]);
    (craft.found, other.found) = (10, 5);
    craft.each_ms = Some(20_000);
    let run = |package: &str, dir: &str, chosen| Run {
        package: package.into(),
        dir: dir.into(),
        chosen,
    };
    let plan = Plan {
        found: 15,
        runs: vec![
            run("craft", "1", 2),
            run("other", "2", 1),
            run("craft", "3", 4),
        ],
        packages: vec![craft, other],
    };
    let read = Read {
        tested: 4,
        caught: 4,
        complete: false,
        files: BTreeSet::from(["src/a.rs".to_owned(), "src/b.rs".to_owned()]),
        failed: vec![("other".into(), "error[E0425]: x".into(), "/r/log".into())],
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::TimedOut { secs: 600 });
    assert!(line.contains("; 4 of 10 tested — a sample"), "{line}");
    assert!(
        line.contains(" — run short: 4 of 10 tested before it was stopped"),
        "{line}"
    );
    assert!(!line.contains("of 15"), "{line}");
    assert!(short);
}

/// Nothing tested, one package's baseline failed and another's run cut: each is named for what
/// happened to it, not the whole workspace for the first failure.
#[test]
fn nothing_tested_names_each_failed_baseline_and_the_cut_beside_it() {
    let mut plan = plan(
        vec![
            package("a", unit(), &["src/a.rs"]),
            package("b", unit(), &["src/b.rs"]),
        ],
        1,
    );
    // Both packages' mutants; the cut counts only `b`'s, `a`'s said beside its baseline.
    plan.found = 8;
    let read = Read {
        complete: false,
        failed: vec![("a".into(), "error[E0425]: x".into(), "/r/a.log".into())],
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::TimedOut { secs: 600 });
    assert!(!line.contains("unmutated workspace"), "{line}");
    assert!(
        line.contains("the unmutated tree did not build or pass the tests `a`'s mutants run (error[E0425]: x), so none of them was tested; its log: /r/a.log"),
        "{line}"
    );
    assert!(
        line.contains("run short: 0 of 4 tested before it was stopped, the rest neither survived nor died (their budget ran out after 600s)"),
        "{line}"
    );
    assert!(short);
}

/// Nothing tested as every package's baseline failed: each package is named with its cause.
#[test]
fn nothing_tested_as_every_baseline_failed_names_each_package_and_its_cause() {
    let plan = plan(
        vec![
            package("a", unit(), &["src/a.rs"]),
            package("b", unit(), &["src/b.rs"]),
        ],
        1,
    );
    let read = Read {
        complete: true,
        failed: vec![
            ("a".into(), "error[E0425]: x".into(), "/r/a.log".into()),
            ("b".into(), "test t failed".into(), "/r/b.log".into()),
        ],
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::Exited { code: Some(4) });
    assert!(
        line.starts_with("mutants of the change did not run: "),
        "{line}"
    );
    for (p, cause, log) in [
        ("a", "error[E0425]: x", "/r/a.log"),
        ("b", "test t failed", "/r/b.log"),
    ] {
        assert!(
            line.contains(&format!("`{p}` ({cause}; its log: {log})")),
            "{line}"
        );
    }
    assert!(!line.contains("workspace did not"), "{line}");
    assert!(short);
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

/// The one package's baseline failed and nothing was tested: the run did not run, said so first.
#[test]
fn nothing_tested_as_the_one_package_failed_its_baseline_says_the_mutants_did_not_run() {
    let plan = plan(vec![package("craft", unit(), &["src/a.rs"])], 1);
    let read = Read {
        complete: true,
        failed: vec![("craft".into(), "error[E0425]: x".into(), "/r/log".into())],
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::Exited { code: Some(4) });
    assert_eq!(
        line,
        "mutants of the change did not run: the unmutated tree did not build or pass the tests each package's mutants run — `craft` (error[E0425]: x; its log: /r/log) —, so no mutant's outcome means anything — they run in a copy of the checkout's tracked and unignored files (realm @nick/craft, node #653)"
    );
    assert!(short);
}

/// One run per package that chose fewer than it found and went through: the worker sampled, and
/// with no cost measured, none more fit the budget.
#[test]
fn a_run_through_that_chose_fewer_than_it_found_is_a_sample_none_more_fit() {
    let plan = plan(vec![package("craft", unit(), &["src/a.rs", "src/b.rs"])], 2);
    let read = Read {
        tested: 2,
        caught: 2,
        complete: true,
        files: BTreeSet::from(["src/a.rs".to_owned(), "src/b.rs".to_owned()]),
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::Exited { code: Some(0) });
    assert!(
        line.ends_with("; 2 of 4 tested — a sample, as they do not all fit the budget, chosen so each changed file is represented: one mutant of each file first, then the rest in turn across its package's files, none more fit"),
        "{line}"
    );
    assert!(!short);
}

/// Every run wrote its end, but the worker was stopped before it came to sample: what was left is
/// the cut's, said as a short run, never a sample of the budget.
#[test]
fn a_worker_stopped_after_its_first_runs_took_no_sample() {
    let plan = plan(vec![package("craft", unit(), &["src/a.rs", "src/b.rs"])], 2);
    let read = Read {
        tested: 2,
        caught: 2,
        complete: true,
        files: BTreeSet::from(["src/a.rs".to_owned(), "src/b.rs".to_owned()]),
        ..Read::default()
    };
    let (line, short) = line(&plan, &read, &Came::TimedOut { secs: 600 });
    assert!(!line.contains("a sample"), "{line}");
    assert!(line.contains(" — run short: 2 of 4 tested"), "{line}");
    assert!(short);
}
