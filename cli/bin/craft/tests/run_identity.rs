//! What `craft review run` asks OpenCode of itself for its attempt lines (realm @nick/craft, node
//! #89): nothing more once the start is refused, and, once the run is open, its configuration's
//! model on a private server of its own, before the first task.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// A repository whose branch adds `src/lib.rs` over `origin/main`.
fn repo(tmp: &Path) -> PathBuf {
    let code = tmp.join("repo");
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(&code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("README.md"), "r\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "init"]);
    git(&code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "feat: add f"]);
    code
}

/// An OpenCode 2.x listing `review-task`, logging each call's words to `calls`; every task fails.
fn host(tmp: &Path) -> PathBuf {
    let path = tmp.join("host");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$1 $2\" in --version*) echo 'opencode v2.5.1';; 'debug agents') echo '[{{\"id\":\"review-task\",\"model\":{{\"providerID\":\"q\",\"id\":\"own\"}}}}]';; '--standalone debug') echo '[{{\"type\":\"document\",\"info\":{{\"model\":\"p/m\"}}}}]';; *) exit 1;; esac\n",
        tmp.join("calls").display()
    );
    common::write_executable(&path, &script).unwrap();
    path
}

fn review(tmp: &Path, base: &str) -> Output {
    let (repo, host) = (repo(tmp), host(tmp));
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["review", "run", "--backend", "opencode", "--base", base])
        .args(["--no-gate", "--no-recall", "--depth", "light", "--run-dir"])
        .arg(tmp.join("run"))
        .arg("--cwd")
        .arg(&repo)
        .arg("--host-bin")
        .arg(&host)
        .arg("--craft-root")
        .arg(checkout)
        .env("HOME", tmp)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_MEMORY")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

fn calls(tmp: &Path) -> Vec<String> {
    std::fs::read_to_string(tmp.join("calls"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_start_refused_asks_opencode_nothing_more() {
    let tmp = tempfile::tempdir().unwrap();
    let out = review(tmp.path(), "origin/no-such-branch");
    assert_ne!(out.status.code(), Some(0), "{out:?}");
    let calls = calls(tmp.path());
    assert!(
        calls.iter().any(|c| c == "debug agents"),
        "the preflight ran: {calls:?}"
    );
    assert!(
        !calls.iter().any(|c| c.contains("config")),
        "nothing more asked: {calls:?}"
    );
}

#[test]
fn an_open_run_asks_opencode_its_configuration_on_a_private_server_before_its_first_task() {
    let tmp = tempfile::tempdir().unwrap();
    let out = review(tmp.path(), "origin/main");
    let calls = calls(tmp.path());
    let config = calls
        .iter()
        .position(|c| c == "--standalone debug config")
        .unwrap_or_else(|| panic!("asked once: {calls:?}\n{out:?}"));
    let first_task = calls.iter().position(|c| c.starts_with("run "));
    assert!(
        first_task.is_some_and(|t| t > config),
        "before the first task: {calls:?}"
    );
    assert_eq!(
        calls.iter().filter(|c| c.contains("config")).count(),
        1,
        "{calls:?}"
    );
}

#[test]
fn each_attempt_line_names_the_model_its_agent_runs_on_as_the_preflight_listed_it() {
    let tmp = tempfile::tempdir().unwrap();
    let out = review(tmp.path(), "origin/main");
    let ledger = std::fs::read_to_string(tmp.path().join("run/tasks.jsonl"))
        .unwrap_or_else(|e| panic!("{e}: {out:?}"));
    let attempts: Vec<serde_json::Value> = ledger
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .filter(|l: &serde_json::Value| l["kind"] == "attempt" || l.get("got").is_some())
        .collect();
    assert!(!attempts.is_empty(), "{ledger}");
    for a in &attempts {
        assert_eq!(
            (a["hostVersion"].as_str(), a["defaultModel"].as_str()),
            (Some("opencode v2.5.1"), Some("q/own")),
            "{a}"
        );
    }
}
