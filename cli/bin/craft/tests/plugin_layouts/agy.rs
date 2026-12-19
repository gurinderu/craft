//! The packaged instructions and their shell examples, not a model's choice of tools.

use super::{checkout, common, git, git_out, reviewed};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn package(from: &Path, to: &Path) -> bool {
    Command::new("sh")
        .arg(from.join("integrations/agy/package.sh"))
        .arg(to)
        .output()
        .unwrap()
        .status
        .success()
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
        "fresh private directory outside the checkout under a trusted absolute path",
        "mktemp -d",
        "umask 077",
        "0600",
        "remove the file",
        "exit trap before writing",
        "failure or interruption",
        "Never put records in command\narguments, logs or the report",
        "--no-recall --prior-decisions \"$file\"",
        "--no-recall --recall-degraded=\"no private transfer\"",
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
    git(
        &repo,
        &["update-ref", "refs/remotes/origin/release", "HEAD"],
    );
    let fork = git_out(&repo, &["rev-parse", "HEAD"]);
    git(&repo, &["commit", "--allow-empty", "-qm", "reviewed"]);
    let head = git_out(&repo, &["rev-parse", "HEAD"]);
    let (head, fork) = (head.trim(), fork.trim());
    git(&repo, &["commit", "--allow-empty", "-qm", "checkout drift"]);
    cmd.current_dir(&repo)
        .env("report", "/a report")
        .env("target", "origin/release");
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
        flags(cmd.env("reviewed", fork).env("report", "/other"), "triage"),
        ["--report", "/other", "--base", fork, "--no-recall"]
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
    assert!(body.contains("originalCommit { oid }"));
    assert!(body.contains("originalLine"));
    assert!(body.contains("Use that original commit's\nOID as the reviewed SHA"));
    assert!(body.contains("Establish the reviewed SHA of any supplied report independently"));
    assert!(
        body.contains("Append to a copy of a supplied report only for\nthreads with that same SHA")
    );
    assert!(body.contains("one report and one run per reviewed SHA"));
    assert!(body.contains("Keep separate threads even at identical locations"));
    assert!(
        root.join("craft/content/prompts/triage-gather-pr.md")
            .is_file()
    );
}

#[test]
fn run_sh_ignores_cdpath_when_invoked_by_relative_path() {
    let tmp = tempfile::tempdir().unwrap();
    let parent = tmp.path().canonicalize().unwrap();
    let root = installed(&parent);
    let decoy = parent.join("decoy");
    fs::create_dir_all(decoy.join("installed/craft")).unwrap();
    let bin = parent.join("print-root");
    common::write_executable(&bin, "#!/bin/sh\nprintf '%s\\0' \"$CRAFT_ROOT\" \"$@\"\n").unwrap();
    let out = Command::new("sh")
        .args(["installed/run.sh", "review", "--no-recall"])
        .current_dir(&parent)
        .env("CDPATH", format!("{}:.", decoy.display()))
        .env("CRAFT_BIN", &bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!(
            "{}\0review\0run\0--backend\0agy\0--no-recall\0",
            root.join("craft").display()
        )
    );
}

#[test]
fn run_sh_handles_leading_dash_relative_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let parent = tmp.path().canonicalize().unwrap();
    let root = parent.join("-craft-dir");
    assert!(package(&checkout(), &root));
    let bin = parent.join("print-root");
    common::write_executable(&bin, "#!/bin/sh\nprintf '%s\\0' \"$CRAFT_ROOT\" \"$@\"\n").unwrap();
    let out = Command::new("sh")
        .args(["--", "-craft-dir/run.sh", "review", "--no-recall"])
        .current_dir(&parent)
        .env("CRAFT_BIN", &bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!(
            "{}\0review\0run\0--backend\0agy\0--no-recall\0",
            root.join("craft").display()
        )
    );
}
