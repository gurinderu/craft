//! A delegated review's stdin is its reply channel, held open by the caller: `--prior-decisions -`
//! would read it to its end and wait forever, so the pair is refused before anything reads stdin.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn delegate_with_prior_decisions_from_stdin_is_refused_without_reading_it() {
    let tmp = tempfile::tempdir().unwrap();
    let run = tmp.path().join("run");
    let mut child = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["review", "run", "--backend", "opencode", "--events", "json"])
        .args(["--delegate", "--agents", "review-task"])
        .args(["--prior-decisions", "-"])
        .arg("--run-dir")
        .arg(&run)
        .arg("--cwd")
        .arg(tmp.path())
        .env("HOME", tmp.path())
        .env("CRAFT_CODE_GRAPH", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The reply channel stays open, as the caller keeps it: a read to its end never returns.
    let input = child.stdin.take().unwrap();
    let bound = Instant::now() + Duration::from_secs(20);
    while child.try_wait().unwrap().is_none() && Instant::now() < bound {
        std::thread::sleep(Duration::from_millis(20));
    }
    let hung = child.try_wait().unwrap().is_none();
    if hung {
        child.kill().unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(!hung, "the review waited on its open stdin");
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(
        said.contains("--delegate cannot share stdin with --prior-decisions (-)"),
        "{said}"
    );
    assert!(said.contains("Nothing ran"), "{said}");
    assert!(!run.exists(), "no run was started");
}

#[test]
fn prior_decisions_from_stdin_without_delegate_is_not_refused_for_it() {
    let tmp = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["review", "run", "--backend", "codex"])
        .args(["--host-bin", "/nonexistent/codex", "--prior-decisions", "-"])
        .arg("--cwd")
        .arg(tmp.path())
        .env("HOME", tmp.path())
        .env("CRAFT_CODE_GRAPH", "")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(!said.contains("cannot share stdin"), "{said}");
}
