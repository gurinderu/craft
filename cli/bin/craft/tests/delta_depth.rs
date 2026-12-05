//! A delta round goes light and without the repository's own reviewers unless its caller names the
//! depth or the extra lenses (realm @nick/craft, node #594), through the engine's arguments of
//! `review start` and through `review run`; a run that is no delta keeps the full default.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A branch over `origin/main` with a reviewed commit and a fix commit after it; the reviewed
/// commit, the base of a delta round.
fn branch(code: &Path) -> String {
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "init"]);
    git(code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(code, &["commit", "-qam", "feat: f"]);
    let reviewed = git(code, &["rev-parse", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    git(code, &["commit", "-qam", "fix: f"]);
    reviewed
}

fn craft(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", home)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

struct Fixture {
    _tmp: tempfile::TempDir,
    code: PathBuf,
    home: PathBuf,
    run: PathBuf,
    reviewed: String,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let (code, home) = (tmp.path().join("repo"), tmp.path().join("home"));
    let reviewed = branch(&code);
    let run = tmp.path().join("run");
    Fixture {
        _tmp: tmp,
        code,
        home,
        run,
        reviewed,
    }
}

/// The run's depth and how its extra lenses were chosen, as its state holds them.
fn chosen(run: &Path) -> (bool, String) {
    let state: Value =
        serde_json::from_slice(&std::fs::read(run.join("state.json")).unwrap()).unwrap();
    let how = state["extra"]["how"].as_str().unwrap().to_owned();
    (state["light"].as_bool().unwrap(), how)
}

/// `review start` given the engine's arguments `args` over the fixture's repository.
fn started(f: &Fixture, args: Value) -> (bool, String) {
    let mut args = args;
    args["repo"] = json!(f.code);
    args["gate"] = json!(false);
    args["_recalled"] = json!(true);
    let file = f.run.with_extension("args.json");
    std::fs::write(&file, args.to_string()).unwrap();
    let mut cmd = vec!["review", "start", "--run-dir", f.run.to_str().unwrap()];
    cmd.extend(["--engine-args", file.to_str().unwrap()]);
    let out = craft(&f.home, &cmd);
    assert!(out.status.success(), "{out:?}");
    chosen(&f.run)
}

#[test]
fn a_delta_start_naming_no_depth_goes_light_without_the_repos_reviewers() {
    let f = fixture();
    let args = json!({ "base": f.reviewed, "delta": true, "fresh": true });
    assert_eq!(started(&f, args), (true, "off".to_owned()));
}

#[test]
fn a_delta_start_naming_full_depth_stays_full() {
    let f = fixture();
    let args = json!({ "base": f.reviewed, "delta": true, "fresh": true, "depth": "full" });
    assert_eq!(started(&f, args), (false, "off".to_owned()));
}

#[test]
fn a_delta_start_naming_its_extra_lenses_runs_them() {
    let f = fixture();
    let args =
        json!({ "base": f.reviewed, "delta": true, "fresh": true, "extraLenses": ["reviewer"] });
    assert_eq!(started(&f, args), (true, "named".to_owned()));
}

#[test]
fn a_start_that_is_no_delta_keeps_the_full_default() {
    let f = fixture();
    let args = json!({ "base": "origin/main", "fresh": true });
    assert_eq!(started(&f, args), (false, "off".to_owned()));
}

#[test]
fn a_delta_run_naming_no_depth_goes_light_without_the_repos_reviewers() {
    let f = fixture();
    let host = f.home.join("codex");
    std::fs::create_dir_all(&f.home).unwrap();
    common::write_executable(&host, "#!/bin/sh\ncat > /dev/null\nexit 1\n").unwrap();
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut args = vec!["review", "run", "--backend", "codex", "--no-recall"];
    args.extend(["--no-gate", "--delta", "--fresh", "--base", &f.reviewed]);
    args.extend(["--run-dir", f.run.to_str().unwrap()]);
    args.extend(["--host-bin", host.to_str().unwrap(), "--cwd"]);
    args.extend([f.code.to_str().unwrap(), "--craft-root"]);
    args.push(checkout.to_str().unwrap());
    let out = craft(&f.home, &args);
    assert!(f.run.join("state.json").exists(), "{out:?}");
    assert_eq!(chosen(&f.run), (true, "off".to_owned()));
}
