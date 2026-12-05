//! `craft review run` whose submit's response is lost, recovered as `craft review recover`
//! recovers it (realm @nick/craft, node #731): a review the binary did not end is stopped where it
//! stands and filed INCOMPLETE once; one whose lock cannot be had is of unknown completion and
//! files nothing.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;

use std::path::Path;
use std::process::{Command, Output};

use craft_review::filing::{StopCause, UNFINISHED};
use serde_json::{Value, json};

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(ok.status.success(), "git {args:?}");
}

/// A repository whose branch changes `src/lib.rs` over `origin/main`.
fn branch(code: &Path) {
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "init"]);
    git(code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(code, &["commit", "-qam", "feat: f"]);
}

/// What a dying task says: the account's usage limit, as Codex says it.
const LIMIT: &str = "ERROR: You've hit your usage limit. Try again in 3 hours.";

/// A stand-in Codex whose every task dies saying `said`, having first taken from the run in
/// `$RUN_DIR` what its next submit needs, as `lose` says: its lock, the save of its state, or the
/// directory its next tasks' prompts are written to (which leaves the state writable).
fn host(path: &Path, lose: &str, said: &str) {
    let take = match lose {
        "lock" => r#"rm -f "$run/host-observed.lock"; mkdir -p "$run/host-observed.lock""#,
        "tasks" => r#"rm -rf "$run/tasks"; : > "$run/tasks""#,
        _ => r#"mkdir -p "$run/state.json.tmp""#,
    };
    let script = format!(
        r#"#!/bin/sh
cat > /dev/null
run="$RUN_DIR"
{take}
echo "{said}" >&2
exit 1
"#
    );
    common::write_executable(path, &script).unwrap();
}

fn review(tmp: &Path, lose: &str) -> Output {
    review_saying(tmp, lose, "the stand-in host refuses every task")
}

fn review_saying(tmp: &Path, lose: &str, said: &str) -> Output {
    let (code, home) = (tmp.join("repo"), tmp.join("home"));
    branch(&code);
    let host_bin = tmp.join("codex");
    host(&host_bin, lose, said);
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let run = tmp.join("run");
    let mut args = vec!["review", "run", "--backend", "codex", "--no-recall"];
    args.extend(["--no-gate", "--depth", "light", "--base", "origin/main"]);
    args.extend(["--host-bin", host_bin.to_str().unwrap(), "--cwd"]);
    args.extend([code.to_str().unwrap(), "--craft-root"]);
    args.extend([
        checkout.to_str().unwrap(),
        "--run-dir",
        run.to_str().unwrap(),
    ]);
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(&args)
        .env("HOME", &home)
        .env("RUN_DIR", &run)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

/// The review records the store under `home` holds.
fn records(home: &Path) -> Vec<Value> {
    let Ok(dir) = std::fs::read_dir(home.join(".craft/runs")) else {
        return Vec::new();
    };
    dir.map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with("-workflow-review.json"))
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        .collect()
}

#[test]
fn a_review_whose_submit_was_lost_is_stopped_where_it_stands_and_filed_once() {
    let tmp = tempfile::tempdir().unwrap();
    let out = review(tmp.path(), "save");
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    for line in [
        "review stopped (the binary reports ",
        "state.json.tmp",
        "the run's stop mark — marking the stop in ",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }
    let home = tmp.path().join("home");
    let recs = records(&home);
    assert_eq!(recs.len(), 1, "{recs:?}");
    assert_eq!(
        (&recs[0]["verdict"], &recs[0]["notRun"]),
        (
            &json!("INCOMPLETE"),
            &json!([UNFINISHED, StopCause::Step.note()])
        ),
        "{}",
        recs[0]
    );
}

#[test]
fn a_review_whose_lost_step_met_the_usage_limit_is_filed_and_marked_for_it() {
    let tmp = tempfile::tempdir().unwrap();
    let out = review_saying(tmp.path(), "tasks", LIMIT);
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains("review stopped (the binary reports "),
        "{said}"
    );
    assert!(
        !said.contains("the run's stop mark"),
        "the mark was set: {said}"
    );
    let recs = records(&tmp.path().join("home"));
    assert_eq!(recs.len(), 1, "{recs:?}");
    assert_eq!(
        (&recs[0]["verdict"], &recs[0]["notRun"]),
        (
            &json!("INCOMPLETE"),
            &json!([UNFINISHED, StopCause::Limit.note()])
        ),
        "the stop's cause is the limit the round met: {}",
        recs[0]
    );
    let mark = craft_step::recovered::read(&tmp.path().join("run"));
    assert_eq!(
        mark.as_ref().and_then(|m| m.cause()),
        Some("limit"),
        "the stop is marked for the limit"
    );
}

#[test]
fn a_review_whose_lock_cannot_be_had_is_of_unknown_completion_and_files_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let out = review(tmp.path(), "lock");
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    for line in [
        "lock unavailable: taking the run's lock in ",
        "The review's completion could not be established; no fallback record was filed",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }
    assert!(records(&tmp.path().join("home")).is_empty());
}

#[test]
fn a_review_resume_naming_no_directory_is_answered_no_such_run() {
    let tmp = tempfile::tempdir().unwrap();
    let host_bin = tmp.path().join("codex");
    host(&host_bin, "save", "the stand-in host refuses every task");
    let absent = tmp.path().join("absent");
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["review", "run", "--backend", "codex", "--run"])
        .arg(&absent)
        .arg("--host-bin")
        .arg(&host_bin)
        .env("HOME", tmp.path().join("home"))
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains(&format!(
            "review could not resume: there is no run in {}, no such directory",
            absent.display()
        )),
        "{said}"
    );
    for unsaid in ["Telemetry", "lost the run's last step"] {
        assert!(!said.contains(unsaid), "{unsaid}: {said}");
    }
    assert!(records(&tmp.path().join("home")).is_empty());
    assert!(!absent.exists(), "nothing made there");
}
