//! Each package's mutants run its own unit tests alone, and a sample is tested when they do not
//! all fit the budget (realm @nick/craft, node #902): what the worker hands cargo-mutants, and what
//! the join says of it, over the stand-in cargo of [`super`].

use std::path::Path;
use std::time::Duration;

use super::super::join;
use super::super::plan::Plan;
use super::super::worker::Came;
use super::{
    Answer, LIST_BIG, META_P, MISSED_BIG, answers, cargo, cargo_listing, cargo_with, exe, launched,
    repo, work,
};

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
    let base = r#"{"scenario":"Baseline","summary":"Success","phase_results":[{"phase":"Build","duration":30.0},{"phase":"Test","duration":7.2}]}"#;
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
        runs[1].contains("--baseline skip --timeout 40"),
        "five times the first run's 7.2 s of baseline tests, rounded up: {}",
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
    assert!(
        !line.contains("more survived"),
        "no neighbour survived: {line}"
    );
    assert_eq!(m.degraded_note(), None, "a planned sample ran as asked");
    assert_eq!(m.answer, Answer::Part, "of the change's mutants");
    let plan = Plan::read(&run.path().join("mutants")).unwrap();
    assert_eq!(
        plan.packages[0].files,
        ["src/a.rs", "src/b.rs", "src/c.rs"],
        "the files a sample must represent, each once"
    );
}

/// Two packages, a library and a binary: each one's mutants run against its own unit tests alone —
/// `--lib` for the one, `--bin=<name>` for the other —, and every package has its first ones
/// before any package has more.
#[test]
fn each_of_two_packages_runs_its_own_unit_tests_and_both_have_their_first_ones_first() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let list = r#"[{"name":"p/src/lib.rs:1:1: a","package":"p","file":"p/src/lib.rs"},{"name":"p/src/lib.rs:2:1: b","package":"p","file":"p/src/lib.rs"},{"name":"q/src/main.rs:1:1: c","package":"q","file":"q/src/main.rs"},{"name":"q/src/main.rs:2:1: d","package":"q","file":"q/src/main.rs"}]"#;
    let meta = r#"{"packages":[{"name":"p","targets":[{"name":"p","kind":["lib"]},{"name":"it","kind":["test"]}]},{"name":"q","targets":[{"name":"qq","kind":["bin"]},{"name":"e2e","kind":["test"]}]}],"version":1}"#;
    let first = outcomes(true, &[caught("x", 1, 1)]);
    for n in 1..=4 {
        std::fs::write(bin.path().join(format!("outcomes-{n}.json")), &first).unwrap();
    }
    work(
        top.path(),
        run.path(),
        &cargo_with(bin.path(), (list, meta), &first, 0, 0),
        100,
    );
    let runs = runs(bin.path());
    let at = |name: &str| format!("-F ^{}$", regex::escape(name));
    let order: Vec<(&str, &str)> = vec![
        ("-p p --cargo-arg=--lib -F", "p/src/lib.rs:1:1: a"),
        ("-p q --cargo-arg=--bin=qq -F", "q/src/main.rs:1:1: c"),
        ("-p p --cargo-arg=--lib -F", "p/src/lib.rs:2:1: b"),
        ("-p q --cargo-arg=--bin=qq -F", "q/src/main.rs:2:1: d"),
    ];
    assert_eq!(runs.len(), order.len(), "{runs:?}");
    for (run, (args, name)) in runs.iter().zip(order) {
        assert!(
            run.contains(args) && run.contains(&at(name)),
            "{args} {name}: {run}"
        );
        assert!(!run.contains("--cargo-arg=--test"), "{run}");
    }
}

/// A run that exited without writing its end may have left its mutant in the copy it mutates in
/// place: the worker makes no further run on that copy, and says why.
#[test]
fn a_run_that_exits_before_its_end_ends_the_worker_on_that_copy() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let unended = MISSED_BIG.replace("\"end_time\":\"t\"", "\"end_time\":null");
    let came = work(
        top.path(),
        run.path(),
        &cargo_listing(bin.path(), LIST_BIG, &unended, 0, 2),
        30,
    );
    assert!(
        matches!(&came, Came::Broken { message } if message.contains("may still hold one of its mutants")),
        "{came:?}"
    );
    assert_eq!(runs(bin.path()).len(), 1, "no run after it");
    let (_, line) = join::join(&mut launched(top.path(), run.path()), Duration::ZERO);
    assert!(line.unwrap().contains("no further run was made on it"));
}

/// The outcomes of a package's first run: its baseline's tests took `test_ms`, and each of `rows`.
fn first_of(test_ms: u32, rows: &[String]) -> String {
    let base = format!(
        r#"{{"scenario":"Baseline","summary":"Success","phase_results":[{{"phase":"Build","duration":30.0}},{{"phase":"Test","duration":{}.{:03}}}]}}"#,
        test_ms / 1000,
        test_ms % 1000
    );
    let all: Vec<&str> = std::iter::once(base.as_str())
        .chain(rows.iter().map(String::as_str))
        .collect();
    format!(
        r#"{{"outcomes":[{}],"total_mutants":{},"end_time":"t"}}"#,
        all.join(","),
        rows.len()
    )
}

/// Two packages with more mutants than fit, their first ones costing 20 s and 10 s and their
/// baselines' tests 7.2 s and 2 s, the budget 100 s: the time left is shared between the packages
/// still to run — half of it for the first, all that is left for the second —, each package's rest
/// counted at its own cost and run under its own baseline's timeout.
#[test]
fn the_time_left_is_shared_between_packages_each_at_its_own_cost_and_timeout() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let of = |package: &str, file: &str, n: u32| {
        format!(
            r#"{{"name":"{}","package":"{package}","file":"src/{file}.rs"}}"#,
            named(file, n)
        )
    };
    let list: Vec<String> = (1..=10)
        .map(|n| of("p", "a", n))
        .chain((1..=10).map(|n| of("q", "b", n)))
        .collect();
    let meta = r#"{"packages":[{"name":"p","targets":[{"name":"p","kind":["lib"]}]},{"name":"q","targets":[{"name":"q","kind":["lib"]}]}],"version":1}"#;
    let q_first = first_of(2000, &[caught("b", 1, 10)]);
    std::fs::write(bin.path().join("outcomes-2.json"), q_first).unwrap();
    let cargo = cargo_with(
        bin.path(),
        (&format!("[{}]", list.join(",")), meta),
        &first_of(7200, &[caught("a", 1, 20)]),
        0,
        0,
    );
    work(top.path(), run.path(), &cargo, 100);
    let runs = runs(bin.path());
    assert_eq!(runs.len(), 4, "{runs:?}");
    let chosen = |r: &str| r.matches(" -F ").count();
    // About 50 s of 100 for `p`: 45 planned, 15 of them the run's own start, at 20 s a mutant.
    assert!(
        runs[2].contains("-p p ") && chosen(&runs[2]) == 1,
        "{}",
        runs[2]
    );
    assert!(runs[2].contains("--timeout 40"), "{}", runs[2]);
    // All that is left for `q`: 90 planned, 15 of them the start, at 10 s a mutant.
    assert!(
        runs[3].contains("-p q ") && chosen(&runs[3]) == 7,
        "{}",
        runs[3]
    );
    assert!(runs[3].contains("--timeout 20"), "{}", runs[3]);
}

/// A run given mutants the list named that writes no outcomes is broken, even when it exits 0
/// saying it found none: only the list says the change holds no mutant, so the review is not told
/// the change had none to test when the run's selection went wrong.
#[test]
fn a_run_that_writes_no_outcomes_is_broken_even_when_it_says_it_found_none() {
    let (top, run, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let path = bin.path().join("cargo");
    let script = format!(
        "#!/bin/sh\n{}echo 'INFO No mutants to filter' >&2\nexit 0\n",
        answers(bin.path(), LIST_BIG, META_P)
    );
    exe::write_executable(&path, &script).unwrap();
    let came = work(top.path(), run.path(), &path.display().to_string(), 30);
    assert!(
        matches!(&came, Came::Broken { message } if message.contains("wrote no outcomes (exit Some(0))")),
        "{came:?}"
    );
    let mut m = launched(top.path(), run.path());
    let (found, line) = join::join(&mut m, Duration::ZERO);
    let line = line.unwrap();
    assert!(found.is_empty());
    assert!(
        line.contains("wrote no outcomes") && !line.contains("found no mutant in the change"),
        "{line}"
    );
    assert!(
        m.degraded_note().is_some(),
        "a run with no outcome degrades the review"
    );
}
