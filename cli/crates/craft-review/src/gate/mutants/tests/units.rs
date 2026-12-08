//! Each package's mutants run its own unit tests alone, and a sample is tested when they do not
//! all fit the budget (realm @nick/craft, node #902): what the worker hands cargo-mutants, and what
//! the join says of it, over the stand-in cargo of [`super`].

use std::path::Path;
use std::time::Duration;

use super::super::join;
use super::{LIST_BIG, MISSED_BIG, cargo, cargo_with, launched, repo, work};

/// The cargo-mutants runs the stand-in in `bin` was asked for, by their arguments.
fn runs(bin: &Path) -> Vec<String> {
    let calls = std::fs::read_to_string(bin.join("calls")).unwrap();
    calls
        .lines()
        .filter(|l| l.contains(" -o "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn each_package_s_mutants_run_its_unit_tests_alone_each_chosen_by_its_name() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    work(
        top.path(),
        run.path(),
        &cargo(bin.path(), MISSED_BIG, 0, 2),
        30,
    );
    let runs = runs(bin.path());
    assert_eq!(
        runs.len(),
        2,
        "the first one of the file, then the rest: {runs:?}"
    );
    let first = r"-p p --cargo-arg=--lib -F ^src/lib\.rs:2:32: replace >= with < in big$";
    assert!(
        runs[0].contains(first) && !runs[0].contains("in add"),
        "{}",
        runs[0]
    );
    assert!(
        !runs[0].contains("--baseline"),
        "the first run makes the baseline: {}",
        runs[0]
    );
    let rest = r"-p p --cargo-arg=--lib -F ^src/lib\.rs:1:30: replace \+ with \* in add$";
    assert!(runs[1].contains(rest), "{}", runs[1]);
    assert!(
        runs[1].contains("--baseline skip --timeout 20"),
        "the rest skip the baseline the first made, under its timeout rule: {}",
        runs[1]
    );
    let mut m = launched(top.path(), run.path());
    let (found, line) = join::join(&mut m, Duration::ZERO);
    let line = line.unwrap();
    assert!(
        line.contains("each ran only its own package's unit tests (`p` --lib), so a survivor is a mutant no unit test of its package caught, not proof that no test covers it"),
        "{line}"
    );
    assert!(!line.contains("a sample"), "all were tested: {line}");
    let title = found[0]["title"].as_str().unwrap();
    assert!(
        title.starts_with("A mutant of the change survives its package's unit tests"),
        "{title}"
    );
}

#[test]
fn a_workspace_whose_targets_do_not_read_runs_each_package_s_whole_suite_and_says_so() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let cargo = cargo_with(bin.path(), (LIST_BIG, "{not metadata"), MISSED_BIG, 0, 2);
    work(top.path(), run.path(), &cargo, 30);
    let runs = runs(bin.path());
    assert!(
        runs.iter()
            .all(|r| r.contains("-p p ") && !r.contains("--cargo-arg")),
        "no package narrowed on a guess: {runs:?}"
    );
    let mut m = launched(top.path(), run.path());
    let (found, line) = join::join(&mut m, Duration::ZERO);
    let line = line.unwrap();
    assert!(
        line.contains("`p`'s mutants ran its whole test suite, its unit tests not told apart: the workspace's targets could not be read"),
        "{line}"
    );
    assert!(!line.contains("each ran only"), "{line}");
    assert!(
        found[0]["title"]
            .as_str()
            .unwrap()
            .starts_with("A mutant of the change survives the tests: ")
    );
}

/// A mutant of `file` numbered `n`, as the list and the outcomes name it.
fn named(file: &str, n: u32) -> String {
    format!("src/{file}.rs:{n}:1: replace x with y")
}

fn listed(file: &str, n: u32) -> String {
    format!(
        r#"{{"name":"{}","package":"p","file":"src/{file}.rs"}}"#,
        named(file, n)
    )
}

/// An outcome of a caught mutant that took `secs` to build and test.
fn caught(file: &str, n: u32, secs: u32) -> String {
    format!(
        r#"{{"scenario":{{"Mutant":{{"name":"{}","package":"p","file":"src/{file}.rs","span":{{"start":{{"line":{n},"column":1}},"end":{{"line":{n},"column":2}}}},"genre":"FnValue"}}}},"summary":"CaughtMutant","phase_results":[{{"phase":"Build","duration":{secs}.0}},{{"phase":"Test","duration":0.0}}]}}"#,
        named(file, n)
    )
}

fn outcomes(baseline: bool, rows: &[String]) -> String {
    let base = r#"{"scenario":"Baseline","summary":"Success","phase_results":[{"phase":"Build","duration":30.0},{"phase":"Test","duration":2.0}]}"#;
    let all: Vec<&str> = baseline
        .then_some(base)
        .into_iter()
        .chain(rows.iter().map(String::as_str))
        .collect();
    format!(
        r#"{{"outcomes":[{}],"total_mutants":{},"end_time":"t"}}"#,
        all.join(","),
        rows.len()
    )
}

/// Nine mutants in three files, the first ones costing 20 s each and the budget 100 s: after the
/// first three, as many of the rest as the time left holds — three, one more of each file, in
/// turn — and the report says how many of how many were tested and how they were chosen.
#[test]
fn mutants_that_do_not_fit_are_sampled_so_each_changed_file_is_represented() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let files = ["a", "b", "c"];
    let list: Vec<String> = files
        .iter()
        .flat_map(|f| (1..=3).map(move |n| listed(f, n)))
        .collect();
    let first: Vec<String> = files.iter().map(|f| caught(f, 1, 20)).collect();
    let second: Vec<String> = files.iter().map(|f| caught(f, 2, 20)).collect();
    std::fs::write(bin.path().join("outcomes-2.json"), outcomes(false, &second)).unwrap();
    let cargo = cargo_with(
        bin.path(),
        (&format!("[{}]", list.join(",")), super::META_P),
        &outcomes(true, &first),
        0,
        0,
    );
    work(top.path(), run.path(), &cargo, 100);
    let runs = runs(bin.path());
    assert_eq!(runs.len(), 2, "{runs:?}");
    for f in files {
        let at = |n| format!("-F ^{}$", regex::escape(&named(f, n)));
        assert!(
            runs[0].contains(&at(1)) && !runs[0].contains(&at(2)),
            "{}",
            runs[0]
        );
        assert!(
            runs[1].contains(&at(2)) && !runs[1].contains(&at(3)),
            "{}",
            runs[1]
        );
    }
    assert!(
        runs[1].contains("--baseline skip --timeout 20"),
        "{}",
        runs[1]
    );
    let mut m = launched(top.path(), run.path());
    let (_, line) = join::join(&mut m, Duration::ZERO);
    let line = line.unwrap();
    assert!(
        line.contains("6 of 9 tested — a sample, as they do not all fit the budget, chosen so each changed file is represented: one mutant of each file first, then the rest in turn across its package's files, as many as the budget held at what one cost, measured on the first ones (`p` about 20.0s)"),
        "{line}"
    );
    assert!(
        !line.contains("no mutant of"),
        "every file had one tested: {line}"
    );
    assert_eq!(
        m.degraded_note(),
        None,
        "a planned sample is a whole answer"
    );
}
