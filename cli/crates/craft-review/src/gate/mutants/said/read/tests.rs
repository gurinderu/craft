//! The outcomes of a plan's runs read together (realm @nick/craft, node #902).

use std::path::Path;

use super::super::super::narrow::Tests;
use super::super::super::plan::{Package, Plan, Run};
use super::read;

fn package(name: &str, tests: Tests) -> Package {
    Package {
        name: name.into(),
        tests,
        files: Vec::new(),
        found: 0,
        each_ms: None,
    }
}

fn mutant(file: &str, summary: &str) -> String {
    format!(
        r#"{{"scenario":{{"Mutant":{{"name":"{file}:1:1: x","package":"p","file":"{file}","span":{{"start":{{"line":1,"column":1}}}}}}}},"summary":"{summary}"}}"#
    )
}

/// Writes run `name`'s outcomes — its baseline's summary, when it ran one, and its mutants — and
/// its baseline's log.
fn wrote(dir: &Path, name: &str, baseline: Option<&str>, rows: &[String], log: &str) {
    let out = dir.join("runs").join(name).join("mutants.out");
    std::fs::create_dir_all(out.join("log")).unwrap();
    let base = baseline.map(|s| format!(r#"{{"scenario":"Baseline","summary":"{s}"}}"#));
    let all: Vec<&str> = base
        .iter()
        .map(String::as_str)
        .chain(rows.iter().map(String::as_str))
        .collect();
    std::fs::write(
        out.join("outcomes.json"),
        format!(
            r#"{{"outcomes":[{}],"total_mutants":{},"end_time":"t"}}"#,
            all.join(","),
            rows.len()
        ),
    )
    .unwrap();
    std::fs::write(out.join("log").join("baseline.log"), log).unwrap();
}

#[test]
fn every_run_is_summed_each_failed_baseline_said_once_and_only_a_unit_package_read_as_empty() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let whole = || Tests::Whole { why: "w".into() };
    let plan = Plan {
        found: 9,
        packages: vec![
            package(
                "p",
                Tests::Unit {
                    args: vec!["--lib".into()],
                },
            ),
            package("q", whole()),
            package("r", whole()),
        ],
        runs: ["p", "p", "q", "q", "r"]
            .iter()
            .enumerate()
            .map(|(i, p)| Run {
                package: (*p).into(),
                dir: (i + 1).to_string(),
                chosen: 1,
            })
            .collect(),
    };
    let zero = "running 0 tests\n";
    wrote(
        d,
        "1",
        Some("Success"),
        &[mutant("src/a.rs", "CaughtMutant")],
        zero,
    );
    let rest = [
        mutant("src/b.rs", "CaughtMutant"),
        mutant("src/b.rs", "CaughtMutant"),
        mutant("src/c.rs", "Timeout"),
        mutant("src/c.rs", "Unviable"),
        mutant("src/c.rs", "Timeout"),
    ];
    wrote(d, "2", None, &rest, "");
    wrote(d, "3", Some("Failure"), &[], "error[E0425]: q\n");
    wrote(d, "4", Some("Failure"), &[], "error[E0425]: q again\n");
    wrote(
        d,
        "5",
        Some("Success"),
        &[mutant("src/r.rs", "CaughtMutant")],
        zero,
    );
    let r = read(&plan, d).unwrap().unwrap();
    assert_eq!(
        (r.tested, r.caught, r.timeout, r.unviable),
        (7, 4, 2, 1),
        "summed over every run"
    );
    let failed: Vec<(&str, &str)> = r
        .failed
        .iter()
        .map(|f| (f.0.as_str(), f.1.as_str()))
        .collect();
    assert_eq!(
        failed,
        [("q", "error[E0425]: q")],
        "a run that skipped its baseline failed none, and a package's failure is said once"
    );
    assert_eq!(
        r.empty,
        ["p"],
        "a whole suite that ran no test is not a unit package's"
    );
    assert!(r.complete);
}

#[test]
fn one_run_that_did_not_write_its_end_leaves_the_whole_incomplete() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let plan = Plan {
        found: 2,
        packages: vec![package(
            "p",
            Tests::Unit {
                args: vec!["--lib".into()],
            },
        )],
        runs: ["1", "2"]
            .iter()
            .map(|n| Run {
                package: "p".into(),
                dir: (*n).into(),
                chosen: 1,
            })
            .collect(),
    };
    wrote(
        d,
        "1",
        Some("Success"),
        &[mutant("src/a.rs", "CaughtMutant")],
        "",
    );
    wrote(d, "2", None, &[mutant("src/a.rs", "CaughtMutant")], "");
    let second = d.join("runs/2/mutants.out/outcomes.json");
    let text = std::fs::read_to_string(&second).unwrap();
    std::fs::write(
        &second,
        text.replace(r#""end_time":"t""#, r#""end_time":null"#),
    )
    .unwrap();
    let r = read(&plan, d).unwrap().unwrap();
    assert_eq!(r.tested, 2);
    assert!(!r.complete, "the later run did not end");
}
