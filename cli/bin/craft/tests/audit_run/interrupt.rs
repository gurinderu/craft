#![expect(clippy::unwrap_used, reason = "fixture failures must fail the test")]
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use super::fixture::{Bench, read, result, stdout};

/// The audit started with a host that hangs, sent `signal` once the host runs: its output, and
/// whether the host was ever running.
fn signalled(b: &Bench, signal: &str) -> (Output, bool) {
    let mut child = b
        .command("codex", "hang")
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

/// Whether the host process is gone (or a zombie), killed when it is not.
fn host_gone(b: &Bench) -> bool {
    let pid = std::fs::read_to_string(b.path("pid")).unwrap();
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid.trim()));
    let gone = stat.map_or(true, |s| {
        s.rsplit(')').next().unwrap().trim_start().starts_with('Z')
    });
    if !gone {
        let _killed = Command::new("kill").args(["-KILL", pid.trim()]).status();
    }
    gone
}

#[test]
fn a_signal_stops_the_host_filing_its_stop_then_a_resume_finishes() {
    for (signal, code) in [("-TERM", 143), ("-INT", 130)] {
        let b = Bench::new();
        let (out, ready) = signalled(&b, signal);
        assert!(ready, "host never started");
        assert!(host_gone(&b), "the host outlived craft");
        b.expect(&out, code);
        let said = stdout(&out);
        assert!(
            said.contains(&format!("To resume it: {}.", b.hint("codex"))),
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
        b.expect(&b.resume("codex", "ok"), 0);
        assert_eq!(b.index().len(), 2);
    }
}
