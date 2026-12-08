//! Every command that is the first to make `~/.craft` makes it private to its user, under the
//! umask 002 Ubuntu gives its users (realm @nick/craft, node #653): the hook log, a reviewer's
//! profile, a review's, a triage's and an audit's run directory, the gate's alone, and the run
//! store. Each runs the real binary under `umask 002` with HOME a fresh directory.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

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

/// A home with no `.craft`, and a repository whose branch changes `src/lib.rs` over `origin/main`.
fn fixture(t: &Path) -> (PathBuf, PathBuf) {
    let (home, repo) = (t.join("home"), t.join("repo"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(repo.join("src")).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(
        repo.join("Cargo.toml"),
        "[package]\nname = \"f\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    std::fs::write(repo.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "init"]);
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(repo.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&repo, &["commit", "-qam", "feat: f"]);
    (home, repo)
}

/// craft `args` in `repo` under umask 002, HOME `home`.
fn craft(home: &Path, repo: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new("sh")
        .arg("-c")
        .arg("umask 002 && exec \"$0\" \"$@\"")
        .arg(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .current_dir(repo)
        .env("HOME", home)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_ROLE_HOOK")
        .env_remove("CRAFT_RETRO_HOOK")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// Whether `~/.craft` stands private to its user once `args` ran, and what `args` left in it.
fn made_private(args: &[&str], stdin: &str, report: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let (home, repo) = fixture(tmp.path());
    let mut args: Vec<String> = args
        .iter()
        .map(|a| (*a).replace("{repo}", repo.to_str().unwrap()))
        .collect();
    if report {
        let file = repo.join("report.md");
        std::fs::write(&file, "- [High] src/lib.rs:1 — a finding\n").unwrap();
        args.extend(["--report".into(), file.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = craft(&home, &repo, &args, stdin);
    let craft = home.join(".craft");
    let stat = std::fs::metadata(&craft);
    assert!(
        stat.is_ok(),
        "{args:?} made no ~/.craft ({stat:?}): {out:?}"
    );
    let bits = stat.unwrap().permissions().mode();
    assert_eq!(bits & 0o777, 0o700, "{args:?}: {out:?}");
}

#[test]
fn the_hook_log_makes_craft_s_directory_private() {
    let input = r#"{"cwd": ".", "session_id": "s1", "source": "startup"}"#;
    made_private(&["hook", "session-start"], input, false);
}

#[test]
fn a_reviewers_profile_makes_craft_s_directory_private() {
    made_private(&["init", "--write", "--cwd", "{repo}"], "", false);
}

#[test]
fn a_review_s_run_directory_makes_craft_s_directory_private() {
    made_private(
        &[
            "review",
            "start",
            "--no-recall",
            "--no-gate",
            "--cwd",
            "{repo}",
        ],
        "",
        false,
    );
}

#[test]
fn a_triage_s_run_directory_makes_craft_s_directory_private() {
    made_private(&["triage", "start", "--cwd", "{repo}"], "", true);
}

#[test]
fn an_audit_s_run_directory_makes_craft_s_directory_private() {
    made_private(
        &[
            "audit",
            "start",
            "--no-gate",
            "--no-dimensions",
            "--cwd",
            "{repo}",
        ],
        "",
        false,
    );
}

#[test]
fn the_gate_alone_makes_craft_s_directory_private() {
    let tmp = tempfile::tempdir().unwrap();
    let (home, repo) = fixture(tmp.path());
    // A change of no Rust: the gate has no tool to run, only its run directory to make.
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(repo.join("README.md"), "f\n").unwrap();
    git(&repo, &["add", "README.md"]);
    git(&repo, &["commit", "-qm", "docs: f"]);
    let out = craft(
        &home,
        &repo,
        &["review", "gate", "--base", "origin/main"],
        "",
    );
    assert!(out.status.success(), "{out:?}");
    let bits = std::fs::metadata(home.join(".craft"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(bits & 0o777, 0o700, "{out:?}");
}

#[test]
fn the_run_store_makes_craft_s_directory_private() {
    made_private(&["runs", "retro-done"], "", false);
}
