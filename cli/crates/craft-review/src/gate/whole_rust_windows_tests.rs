//! Paths as a Windows checkout gives them: a package list git built with `/` and `Path::join` added
//! `\` to, read against cargo's `/`-separated member list through the real grouping, and a run's
//! linted packages named with `\` against git's `/`.

use std::path::Path;
use std::time::Duration;

use super::check::{Acc, Cx, Over};
use super::clippy::Package;
use super::devshell::Shell;
use super::lines::Lines;
use super::runner::Runner;
use super::whole_rust::{grouped, unlinted};
use super::whole_rust_tests::{cargo, crates, files, members, workspace};

/// The whole-scope context over `files` of the checkout at `top`, its tools under `tools`.
fn over<'a>(runner: &'a Runner, top: &'a Path, files: &'a [String], lines: &'a Lines) -> Cx<'a> {
    Cx {
        runner,
        top,
        files,
        lines,
        profile: "rust",
        scope: None,
        projects: None,
        locked: false,
        over: Over::Whole { project: false },
    }
}

fn backslashed(m: &str) -> String {
    m.replace('/', "\\")
}

#[test]
fn a_package_list_with_backslashed_manifests_joins_its_workspace_run() {
    let (repo, tools, run_dir) = (
        workspace(&[]),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    cargo(tools.path());
    members(tools.path(), repo.path(), "Cargo.toml", &crates(&[]));
    let top = repo.path().canonicalize().unwrap();
    let path = Some(tools.path().as_os_str().to_owned());
    let runner = Runner::new(Duration::from_secs(30), path, run_dir.path().to_owned());
    let (all, lines) = (files(), Lines::default());
    let cx = over(&runner, &top, &all, &lines);
    let own: Vec<Package> = crates(&[])
        .iter()
        .map(|(m, _)| Package::one(backslashed(m), None))
        .collect();
    let runs = grouped(&cx, &mut Acc::default(), own, (false, Shell::Outside));
    let names: Vec<&str> = runs
        .iter()
        .flat_map(|r| r.names.iter().map(String::as_str))
        .collect();
    assert_eq!(runs.len(), 1, "one run for the workspace");
    assert_eq!(runs[0].manifest, "Cargo.toml");
    assert_eq!(names, ["c0", "c1", "c2", "c3", "c4", "c5", "c6", "c7"]);
}

#[test]
fn a_package_linted_under_a_backslashed_manifest_is_not_named_unlinted() {
    let (repo, run_dir) = (workspace(&[]), tempfile::tempdir().unwrap());
    let top = repo.path().canonicalize().unwrap();
    let runner = Runner::new(Duration::from_secs(30), None, run_dir.path().to_owned());
    let (all, lines) = (files(), Lines::default());
    let cx = over(&runner, &top, &all, &lines);
    let mut acc = Acc {
        linted: crates(&[]).iter().map(|(m, _)| backslashed(m)).collect(),
        ..Acc::default()
    };
    unlinted(&cx, &mut acc);
    assert!(acc.unanswered.is_empty(), "{:?}", acc.unanswered);
}
