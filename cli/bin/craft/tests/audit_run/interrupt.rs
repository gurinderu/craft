#![expect(clippy::unwrap_used, reason = "fixture failures must fail the test")]
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use super::fixture::{Bench, read, result, stdout};
use crate::ours;

/// The audit started with a host that hangs, its processes carrying `mark`, sent `signal` once the
/// host runs: its output, and whether the host was ever running.
fn signalled(b: &Bench, signal: &str, mark: &str, backend: &str) -> (Output, bool) {
    let mut child = b
        .command(backend, "hang")
        .env(ours::MARK, mark)
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let bound = Instant::now() + Duration::from_secs(15);
    while !b.path("pid").exists() && Instant::now() < bound {
        std::thread::sleep(Duration::from_millis(20));
    }
    let ready = b.path("pid").exists();
    if ready {
        // The host carries the test's mark: the test's own, which it may signal later.
        let pid = std::fs::read_to_string(b.path("pid")).unwrap();
        let seen = ours::seen(pid.trim().parse().unwrap(), mark);
        assert!(matches!(seen, Ok(ours::Seen::Ours)), "{seen:?}");
    }
    assert!(
        Command::new("kill")
            .args([signal, &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    let bound = Instant::now() + Duration::from_secs(15);
    while child.try_wait().unwrap().is_none() && Instant::now() < bound {
        std::thread::sleep(Duration::from_millis(20));
    }
    if child.try_wait().unwrap().is_none() {
        child.kill().unwrap();
    }
    (child.wait_with_output().unwrap(), ready)
}

/// What of the host still ran: nothing when it is gone (or a zombie); one still running is killed
/// only while `/proc` shows it the test's own (`mark`), never a pid another process took since
/// (realm @nick/craft, node #959).
fn host_left(b: &Bench, mark: &str) -> Vec<String> {
    let pid = std::fs::read_to_string(b.path("pid")).unwrap();
    ours::outliving(&[pid.trim().parse().unwrap()], mark)
}

#[test]
fn a_signal_stops_the_host_filing_its_stop_then_a_resume_finishes() {
    for (signal, code, backend) in [
        ("-TERM", 143, "codex"),
        ("-INT", 130, "codex"),
        ("-TERM", 143, "agy"),
    ] {
        let b = Bench::new();
        let mark = ours::fresh();
        let (out, ready) = signalled(&b, signal, &mark, backend);
        assert!(ready, "host never started");
        let left = host_left(&b, &mark);
        assert!(left.is_empty(), "the host outlived craft: {left:?}");
        b.expect(&out, code);
        let said = stdout(&out);
        assert!(
            said.contains(&format!("To resume it: {}.", b.hint(backend))),
            "{said}"
        );
        // The stop's record is named once: no word denying a record beside it (realm
        // @nick/craft, node #758).
        assert!(!said.contains("No finished pass was established"), "{said}");
        assert_eq!(result(&out)["exit_code"], code);
        // The stop's INCOMPLETE record, naming the signal, as a stopped review's (realm
        // @nick/craft, node #946); no finished record.
        assert!(
            said.contains("The stop's INCOMPLETE record is in the run store."),
            "{said}"
        );
        assert_eq!(b.index().len(), 1);
        assert!(!b.path("run/record.json").exists());
        assert_eq!(read(&b.path("run/state.json"))["tasks"][0]["retries"], 0);
        b.expect(&b.resume(backend, "ok"), 0);
        assert_eq!(b.index().len(), 2);
    }
}
