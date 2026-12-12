//! `craft review run` over a repository that pins an MCP memory store, on a host whose recall task
//! cannot reach it, with no memory given by its launcher: refused before any task, the fix named,
//! never judged silently without the project's decisions (realm @nick/craft, node #923).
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

/// A repository pinning `mcp iskron @nick/craft` whose branch adds `src/lib.rs`.
fn pinned_repo(tmp: &Path) -> PathBuf {
    let code = tmp.join("repo");
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(&code, &["init", "-q", "-b", "main"]);
    std::fs::write(
        code.join("AGENTS.md"),
        "craft-memory: mcp iskron @nick/craft\n",
    )
    .unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "init"]);
    git(&code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "feat: add f"]);
    code
}

/// A host that answers opencode's version and agent list (`agents`, a JSON array) and marks any
/// other call — a task — in `ran`.
fn host(tmp: &Path, agents: &str) -> PathBuf {
    let path = tmp.join("host");
    let ran = tmp.join("ran");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.4.3';; debug) echo '{agents}';; *) : > '{}'; exit 1;; esac\n",
        ran.display()
    );
    common::write_executable(&path, &script).unwrap();
    path
}

fn review(tmp: &Path, backend: &str, agents: &str, extra: &[&str]) -> Output {
    let (repo, host) = (pinned_repo(tmp), host(tmp, agents));
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args([
            "review",
            "run",
            "--backend",
            backend,
            "--base",
            "origin/main",
        ])
        .args(["--no-gate", "--run-dir"])
        .arg(tmp.join("run"))
        .arg("--cwd")
        .arg(&repo)
        .arg("--host-bin")
        .arg(&host)
        .arg("--craft-root")
        .arg(checkout)
        .args(extra)
        .env("HOME", tmp)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_MEMORY")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

fn refused(tmp: &Path, out: &Output, why: &str) {
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(2),
        "{said}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains("review: the project's memory is pinned to `mcp iskron @nick/craft` (the craft-memory line in AGENTS.md)")
            && said.contains(why)
            && said.contains("--prior-decisions <file> --no-recall")
            && said.contains("Nothing ran."),
        "{said}"
    );
    assert!(!tmp.join("ran").exists(), "no task ran");
    assert!(!tmp.join("run/state.json").exists(), "no run started");
}

#[test]
fn pi_is_refused_with_no_memory_given() {
    let tmp = tempfile::tempdir().unwrap();
    let out = review(tmp.path(), "pi", "[]", &[]);
    refused(tmp.path(), &out, "pi runs each task with no MCP server");
}

#[test]
fn an_opencode_without_memory_recall_is_refused_with_no_memory_given() {
    let tmp = tempfile::tempdir().unwrap();
    let out = review(tmp.path(), "opencode", r#"[{"id":"review-task"}]"#, &[]);
    refused(
        tmp.path(),
        &out,
        "this OpenCode does not list craft's `memory-recall` agent",
    );
}

#[test]
fn an_opencode_with_memory_recall_or_memory_given_starts() {
    for (agents, extra) in [
        (r#"[{"id":"review-task"},{"id":"memory-recall"}]"#, &[][..]),
        (r#"[{"id":"review-task"}]"#, &["--no-recall"][..]),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let out = review(tmp.path(), "opencode", agents, extra);
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(!said.contains("memory is pinned"), "{said}");
        assert!(tmp.path().join("run/state.json").exists(), "{said}");
    }
}

/// A run started where its recall could reach the store, its recall still pending, resumed on pi:
/// refused before any task, told to resume where the recall reaches the store.
#[test]
fn a_resume_on_a_host_without_the_store_while_the_recall_is_pending_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let tmp = tmp.path();
    let (repo, host) = (pinned_repo(tmp), host(tmp, "[]"));
    let run = tmp.join("run");
    let start = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args([
            "review",
            "start",
            "--base",
            "origin/main",
            "--no-gate",
            "--run-dir",
        ])
        .arg(&run)
        .arg("--cwd")
        .arg(&repo)
        .env("HOME", tmp)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_MEMORY")
        .output()
        .unwrap();
    assert!(start.status.success(), "{start:?}");
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["review", "run", "--backend", "pi", "--run"])
        .arg(&run)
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
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{said}");
    assert!(
        said.contains(
            "recall has not run yet but cannot reach it here: pi runs each task with no MCP server"
        ) && said.contains("Resume it on a host whose recall reaches the store"),
        "{said}"
    );
    assert!(!tmp.join("ran").exists(), "no task ran");
}

/// A review's recall prompt names the backend `CRAFT_MEMORY` alone pins, which wins over the
/// repository's own line (realm @nick/craft, node #923).
#[test]
fn the_review_recall_prompt_names_the_backend_the_environment_pins() {
    let tmp = tempfile::tempdir().unwrap();
    let tmp = tmp.path();
    let (repo, run) = (pinned_repo(tmp), tmp.join("run"));
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args([
            "review",
            "start",
            "--base",
            "origin/main",
            "--no-gate",
            "--run-dir",
        ])
        .arg(&run)
        .arg("--cwd")
        .arg(&repo)
        .env("HOME", tmp)
        .env("CRAFT_CODE_GRAPH", "")
        .env("CRAFT_MEMORY", "harness")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let prompt = std::fs::read_to_string(run.join("tasks/memory-recall.md")).unwrap();
    assert!(
        prompt.contains("Backend: the project pins `harness` (CRAFT_MEMORY)"),
        "{prompt}"
    );
    assert!(!prompt.contains("pins `mcp iskron"), "{prompt}");
}
