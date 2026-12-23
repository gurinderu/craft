use std::io::Write;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::fixture::{Bench, read};
use super::ours;
use super::sigint::default_sigint;

#[test]
fn sigterm_interrupts_ledger_stdin_before_start() {
    interrupt_stdin("--prior-ledger", "-TERM", 15);
}

#[test]
fn sigint_interrupts_ledger_stdin_before_start() {
    interrupt_stdin("--prior-ledger", "-INT", 2);
}

#[test]
fn sigterm_interrupts_decisions_stdin_before_start() {
    interrupt_stdin("--prior-decisions", "-TERM", 15);
}

#[test]
fn sigint_interrupts_decisions_stdin_before_start() {
    interrupt_stdin("--prior-decisions", "-INT", 2);
}

#[expect(clippy::unwrap_used, reason = "fixture failures must fail the test")]
fn interrupt_stdin(flag: &str, signal: &str, number: i32) {
    let b = Bench::new();
    // The read before any handler meets the signal at its action as craft inherits it.
    let mut child = default_sigint(&mut b.command("codex", "ok"))
        .arg("--repo")
        .arg(b.path("repo"))
        .arg("--report")
        .arg(b.path("report.md"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .args([flag, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(b"[").unwrap();
    let bound = Instant::now() + Duration::from_secs(10);
    let reading = loop {
        if super::blocked::reading_stdin(child.id()) {
            break true;
        }
        if child.try_wait().unwrap().is_some() || Instant::now() >= bound {
            break false;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let sent = reading
        && Command::new("kill")
            .args([signal, &child.id().to_string()])
            .status()
            .unwrap()
            .success();
    let bound = Instant::now() + Duration::from_secs(3);
    while child.try_wait().unwrap().is_none() && Instant::now() < bound {
        std::thread::sleep(Duration::from_millis(20));
    }
    let exited = child.try_wait().unwrap().is_some();
    if !exited {
        child.kill().unwrap();
    }
    // Keep the input pipe open until after observing the signal's effect.
    let out = child.wait_with_output().unwrap();
    assert!(reading, "{flag}: never blocked reading stdin: {out:?}");
    assert!(sent, "{flag}: failed to send {signal}");
    assert!(exited, "{flag}: still reading stdin after {signal}");
    assert_eq!(out.status.signal(), Some(number), "{out:?}");
    assert!(b.calls().is_empty(), "no host may run during input");
    assert!(!b.path("run").exists(), "no plan or state before start");
    assert!(b.index().is_empty(), "no record before start");
}

#[test]
fn a_signal_stops_the_host_group_filing_its_stop_not_a_review_then_resumes() {
    for (signal, code) in [("-TERM", 143), ("-INT", 130)] {
        let b = Bench::new();
        let script = std::fs::read_to_string(b.path("host")).unwrap();
        let mark = ours::fresh();
        crate::common::write_executable(&b.path("host"), &ours::marked(&mark, "cat > /dev/null\nsleep 300 &\necho $! > \"$FIXTURE/grandchild\"\necho $$ > \"$FIXTURE/pid.tmp\"\nmv \"$FIXTURE/pid.tmp\" \"$FIXTURE/pid\"\nwait\n")).unwrap();
        let mut child = b
            .command("codex", "ok")
            .arg("--repo")
            .arg(b.path("repo"))
            .arg("--report")
            .arg(b.path("report.md"))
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
        let out = child.wait_with_output().unwrap();
        assert!(ready, "host never started");
        // Craft stopped its host and the host's child: neither of the test's own runs now, and
        // nothing is signalled that `/proc` does not show as the test's.
        let pids: Vec<i32> = ["pid", "grandchild"]
            .iter()
            .map(|f| pid_in(&b, f))
            .collect();
        let outlived = ours::outliving(&pids, &mark);
        assert!(outlived.is_empty(), "outlived craft: {outlived:?}");
        b.expect(&out, code);
        let hint = format!(
            "To resume it: `craft triage run --backend codex --run '{}' --host-bin '{}' --concurrency '1' --no-preflight`.",
            b.path("run").display(),
            b.path("host").display()
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains(&hint), "{stdout}");
        driven_kept(&b);
        stop_filed(&b, &stdout, code);
        assert_eq!(read(&b.path("run/state.json"))["tasks"][0]["retries"], 0);
        crate::common::write_executable(&b.path("host"), &script).unwrap();
        b.expect(&b.resume("codex", "ok"), 0);
        assert_eq!(b.index().len(), 2);
    }
}

/// The state names the command the hint does, which every stop line of the run is told by.
fn driven_kept(b: &Bench) {
    let state = read(&b.path("run/state.json"));
    let flags = serde_json::json!([["--host-bin", b.path("host")], ["--concurrency", "1"]]);
    assert_eq!(
        state.pointer("/args/driven"),
        Some(
            &serde_json::json!({"backend": "codex", "flags": flags, "switches": ["--no-preflight"]})
        )
    );
}

/// The stop's INCOMPLETE record alone, as a stopped review's (realm @nick/craft, node #946): said
/// in the answer, one record, no finished one, naming the signal (exit `code`) that stopped it.
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a fixture failure fails the test it serves"
)]
fn stop_filed(b: &Bench, stdout: &str, code: i32) {
    assert!(
        stdout.contains("The stop's INCOMPLETE record is in the run store."),
        "{stdout}"
    );
    assert_eq!(b.index().len(), 1);
    assert!(!b.path("run/record.json").exists());
    let store = b.path("home/.craft/runs");
    let records: Vec<serde_json::Value> = std::fs::read_dir(&store)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|p| read(&p))
        .filter(|r| r["verdict"] == "INCOMPLETE")
        .collect();
    assert_eq!(records.len(), 1, "{records:?}");
    let said = format!("triage run was stopped by a signal (exit {code})");
    assert!(
        records[0]["notRun"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l.as_str().is_some_and(|l| l.contains(&said))),
        "{said}: {}",
        records[0]
    );
}

/// A signal's stop whose INCOMPLETE record the store holds back — the run's own record waits in a
/// filing intent retained over a conflicting record — is said waiting, with where it waits and the
/// store's remedy, through the real filing: never as filed, filed already or lost (realm
/// @nick/craft, node #946).
#[test]
fn a_signal_s_stop_whose_record_waits_in_a_retained_intent_says_where_and_how() {
    let b = Bench::new();
    let mark = ours::fresh();
    crate::common::write_executable(&b.path("host"), &ours::marked(&mark, "cat > /dev/null\necho $$ > \"$FIXTURE/pid.tmp\"\nmv \"$FIXTURE/pid.tmp\" \"$FIXTURE/pid\"\nexec sleep 300\n")).unwrap();
    let mut child = b
        .new_run("codex", "ok")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let bound = Instant::now() + Duration::from_secs(15);
    while !b.path("pid").exists() && Instant::now() < bound {
        std::thread::sleep(Duration::from_millis(20));
    }
    if !b.path("pid").exists() {
        let _killed = child.kill();
        let out = child.wait_with_output().unwrap();
        panic!("host never started: {out:?}");
    }
    // The run's own record, attempted by a writer killed after its intent, and a later writer's
    // record laid where it was to land: the store retains the intent.
    let id = read(&b.path("run/state.json"))["args"]["record"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    std::fs::write(
        b.path("run/filing.json"),
        r#"{"record": "attempted", "file": "", "lost": []}"#,
    )
    .unwrap();
    let store = b.path("home/.craft/runs");
    let name = "2026-12-01T10-00-00Z-workflow-triage-findings.json";
    let record = serde_json::json!({"ts": "2026-12-01T10-00-00Z", "kind": "workflow",
        "name": "triage-findings", "verdict": "Approve", "filingId": id});
    let text = serde_json::to_string_pretty(&record).unwrap();
    let intents = store.join(".filing-intents");
    std::fs::create_dir_all(&intents).unwrap();
    let intent = serde_json::json!({"file": name, "before": null, "proofs": [],
        "finalizing": "", "record": text});
    std::fs::write(intents.join(name), intent.to_string()).unwrap();
    std::fs::write(store.join(name), r#"{"a":"a later writer"}"#).unwrap();
    assert!(
        Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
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
    let out = child.wait_with_output().unwrap();
    let outlived = ours::outliving(&[pid_in(&b, "pid")], &mark);
    assert!(outlived.is_empty(), "the host outlived craft: {outlived:?}");
    b.expect(&out, 143);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(WAITS), "{stdout}");
    assert!(
        stdout.contains(&intents.join(name).display().to_string())
            && stdout.contains("jq -j .record <intent> > <detail>"),
        "{stdout}"
    );
    assert!(
        !stdout.contains("filed already") && !stdout.contains("is in the run store"),
        "{stdout}"
    );
    assert!(b.index().is_empty(), "{:?}", b.index());
}

/// The answer's line for a stop's record waiting in a conflicting filing intent
/// (`craft_step::unfinished::WAITS`).
const WAITS: &str = "The stop's INCOMPLETE record waits in a conflicting filing intent";

/// The pid a host wrote into the bench's `file`.
#[expect(
    clippy::unwrap_used,
    reason = "a fixture failure fails the test it serves"
)]
fn pid_in(b: &Bench, file: &str) -> i32 {
    std::fs::read_to_string(b.path(file))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}
