//! A delegated audit's stdin is its reply channel, held open by the caller: an argument that reads
//! stdin to its end would wait forever, so it is refused before anything reads it.
use std::process::Stdio;
use std::time::{Duration, Instant};

use super::fixture::{Bench, result, stdout};

#[test]
fn delegate_with_prior_decisions_from_stdin_is_refused_without_reading_it() {
    let b = Bench::new();
    let mut child = b
        .command("opencode", "ok")
        .args(["--delegate", "--agents", "review-task"])
        .args(["--prior-decisions", "-"])
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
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
    assert!(!hung, "the audit waited on its open stdin");
    b.expect(&out, 2);
    let answer = stdout(&out);
    assert!(answer.starts_with("Audit refused: "), "{answer}");
    assert!(
        answer.contains("--delegate cannot share stdin with --prior-decisions (-)"),
        "{answer}"
    );
    assert_eq!(result(&out)["exit_code"], 2);
    assert!(!b.path("run").exists());
    assert!(b.calls().is_empty());
}
