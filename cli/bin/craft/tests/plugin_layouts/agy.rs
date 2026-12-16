//! The packaged instructions and their shell examples, not a model's choice of tools.

use super::{checkout, codex_copy, common, git_out, reviewed};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn package(from: &Path, to: &Path) -> bool {
    Command::new("sh")
        .arg(from.join("integrations/agy/package.sh"))
        .arg(to)
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn failed_copy_frees_only_its_own_destination_for_retry() {
    let tmp = tempfile::tempdir().unwrap();
    let from = tmp.path().join("source");
    let to = tmp.path().join("new package");
    codex_copy(&from);
    let last = "integrations/shared/craft-fetch-http.sh";
    fs::remove_file(from.join(last)).unwrap();
    assert!(!package(&from, &to));
    assert!(!to.exists(), "partial package blocks a retry");
    fs::copy(checkout().join(last), from.join(last)).unwrap();
    assert!(package(&from, &to));
    assert!(to.join("craft").join(last).is_file());
    let mine = to.join("keep");
    fs::write(&mine, "existing").unwrap();
    assert!(!package(&from, &to));
    assert_eq!(fs::read_to_string(mine).unwrap(), "existing");
}

#[test]
fn failed_copy_does_not_remove_a_replacement_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let to = tmp.path().join("-package");
    common::write_executable(
        &tmp.path().join("cp"),
        "#!/bin/sh\nset -e\nmv \"$OUT\" \"$OUT.old\"\nmkdir \"$OUT\"\ntouch \"$OUT/theirs\"\nexit 42\n",
    )
    .unwrap();
    let status = Command::new("sh")
        .arg(checkout().join("integrations/agy/package.sh"))
        .arg("-package")
        .current_dir(tmp.path())
        .env("OUT", &to)
        .env(
            "PATH",
            format!(
                "{}:{}",
                tmp.path().display(),
                std::env::var("PATH").unwrap()
            ),
        )
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(42));
    assert!(to.join("theirs").is_file());
}

fn installed(parent: &Path) -> PathBuf {
    let root = parent.join("installed");
    assert!(package(&checkout(), &root));
    root
}

fn skill(root: &Path, kind: &str) -> String {
    fs::read_to_string(root.join(format!("skills/craft-{kind}/SKILL.md"))).unwrap()
}

#[test]
fn every_entry_points_to_the_trust_check_before_mcp_recall() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    for kind in ["review", "triage", "audit"] {
        let entry = skill(&root, kind);
        assert!(entry.contains(&format!("$root/skills/craft-{kind}/SKILL.md")));
        assert!(entry.contains("Read `\"$root/launch.md\"` first"), "{kind}");
    }
    let launch = fs::read_to_string(root.join("launch.md")).unwrap();
    let (guard, recall) = launch.split_once("recall in this session").unwrap();
    for required in [
        "Before any MCP call",
        "independent project-to-store binding",
        "explicit user confirmation",
        "checkout alone never authorizes",
        "make no MCP calls",
        "--no-recall --recall-degraded=",
    ] {
        assert!(guard.contains(required), "missing {required}");
    }
    for required in [
        "outside the checkout",
        "umask 077",
        "0600",
        "remove the file",
        "exit trap",
        "failure or interruption",
    ] {
        assert!(recall.contains(required), "missing {required}");
    }
}

fn example(root: &Path, kind: &str) -> Command {
    let body = skill(root, kind);
    let (_, block) = body.split_once("```sh\n").unwrap();
    let (script, _) = block.split_once("\n```").unwrap();
    let bin = root.with_file_name("print-args");
    common::write_executable(&bin, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").unwrap();
    let mut cmd = Command::new("sh");
    cmd.args(["-c", script, "sh", "--no-recall"])
        .env("CRAFT_BIN", bin)
        .env("root", root);
    cmd
}

fn flags(cmd: &mut Command, kind: &str) -> Vec<String> {
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let args = String::from_utf8(out.stdout).unwrap();
    args.strip_prefix(&format!("{kind}\nrun\n--backend\nagy\n"))
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn review_keeps_the_pr_target_or_the_requested_base() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let mut cmd = example(&root, "review");
    cmd.env("pr", "17")
        .env_remove("target")
        .env_remove("requested_base");
    assert!(!cmd.output().unwrap().status.success());
    cmd.env("target", "origin/release");
    for (requested, base) in [("", "origin/release"), ("v1", "v1")] {
        assert_eq!(
            flags(cmd.env("requested_base", requested), "review"),
            ["--pr", "17", "--base", base, "--no-recall"]
        );
    }
}

#[test]
fn triage_uses_the_reviewed_commit_and_only_a_distinct_fork() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let mut cmd = example(&root, "triage");
    let repo = tmp.path().join("repo");
    reviewed(&repo);
    let head = git_out(&repo, &["rev-parse", "HEAD"]);
    let fork = git_out(&repo, &["rev-parse", "origin/main"]);
    let (head, fork) = (head.trim(), fork.trim());
    super::git(&repo, &["commit", "--allow-empty", "-qm", "checkout drift"]);
    cmd.current_dir(&repo)
        .env("report", "/a report")
        .env("target", "origin/main");
    assert_eq!(
        flags(cmd.env("reviewed", head), "triage"),
        [
            "--report",
            "/a report",
            "--base",
            head,
            "--pr-base",
            fork,
            "--no-recall"
        ]
    );
    assert_eq!(
        flags(cmd.env("reviewed", fork), "triage"),
        ["--report", "/a report", "--base", fork, "--no-recall"]
    );
    assert!(
        !cmd.env("target", "missing")
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn triage_import_requires_the_thread_node_id_even_at_identical_sites() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let body = skill(&root, "triage");
    assert!(body.contains("`thread_id`"));
    assert!(body.contains("thread's node `id`"));
    assert!(body.contains("never a comment ID"));
    assert!(
        root.join("craft/content/prompts/triage-gather-pr.md")
            .is_file()
    );
}
