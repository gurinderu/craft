//! `craft review run --events json --delegate` end to end, the binary itself run (realm
//! @nick/craft, node #686): the events on stderr and the answer on stdout, with a stderr nobody
//! reads (realm @nick/craft, node #690) and with one that is read.
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    reason = "the test's helpers fail the test loudly, like the tests they serve"
)]

mod common;
#[path = "run_interrupt/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "each test crate uses its own part of it")]
#[path = "../../../test-support/ours.rs"]
mod ours;
#[path = "../../../test-support/pipes.rs"]
mod pipes;
#[path = "../../../test-support/stream.rs"]
mod stream;

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::stream::no_event;
use fixture::Bench;
use pipes::{drained, full_stderr, settled};
use serde_json::Value;

/// `craft review run --delegate` over the repository, its events on stderr and stdin left for the
/// test to take: the delegating process's end of the replies. No `opencode` runs.
fn delegated(bench: &Bench) -> Command {
    let mut cmd = bench.command("opencode", false);
    cmd.args(["--delegate", "--agents", "review-task", "--events", "json"]);
    cmd
}

/// [`delegated`]'s run in `run` resumed.
fn resumed(bench: &Bench, run: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.args(["review", "run", "--backend", "opencode", "--events", "json"])
        .args(["--delegate", "--agents", "review-task", "--run", run])
        .arg("--craft-root")
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
        .env("HOME", &bench.home)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_MEMORY")
        .current_dir(&bench.repo)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

/// The next event of `kind` on `stderr`, and the phases named and the events seen before it.
fn event_of(stderr: &mut impl BufRead, kind: &str) -> (Value, Vec<String>) {
    let (mut line, mut before) = (String::new(), Vec::new());
    loop {
        line.clear();
        assert!(
            stderr.read_line(&mut line).unwrap() != 0,
            "the stream ended before {kind}: {before:?}"
        );
        let event: Value = serde_json::from_str(&line).unwrap();
        let text = |key| event.get(key).and_then(Value::as_str).unwrap().to_owned();
        let this = text("type");
        if this == kind {
            return (event, before);
        }
        // Past these nothing more is said without the test: the wait would never end.
        assert!(
            this != "task" && this != "result",
            "{this} came before {kind}: {before:?}"
        );
        before.push(if this == "phase" {
            format!("phase {}", text("name"))
        } else {
            this
        });
    }
}

/// The kinds of each event on `stderr`, each one whole JSON line, up to and including the result,
/// which is returned; `end_input` runs under each task.
fn events_up_to_the_result(
    stderr: &mut impl BufRead,
    mut end_input: impl FnMut(),
) -> (Vec<String>, Value) {
    let (mut line, mut kinds) = (String::new(), Vec::new());
    loop {
        line.clear();
        assert!(
            stderr.read_line(&mut line).unwrap() != 0,
            "the stream ended before the result: {kinds:?}"
        );
        let event: Value = serde_json::from_str(&line).unwrap();
        let kind = event
            .get("type")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned();
        let last = kind == "result";
        if kind == "task" {
            end_input();
        }
        kinds.push(kind);
        if last {
            return (kinds, event);
        }
    }
}

#[test]
fn an_unread_stderr_does_not_hang_the_run() {
    let bench = Bench::new();
    let (_unread, stderr) = full_stderr();
    let mut child = delegated(&bench)
        .stdin(Stdio::piped())
        .stderr(stderr)
        .spawn()
        .unwrap();
    let answer = drained(child.stdout.take().unwrap());
    // Time for the run to come up and hand out its first task, so that the input closes on a
    // task in flight. Nothing here sees that it was handed out — its event is in the stderr
    // nobody reads — and a first hand-out after the closing fails with the same answer.
    std::thread::sleep(Duration::from_millis(1500));
    drop(child.stdin.take());
    let status = settled("the run", &mut child, Duration::from_secs(20));
    let answer = answer.join().unwrap();
    assert_eq!(status.code(), Some(1), "{status}\n{answer}");
    assert!(answer.contains("INCOMPLETE"), "{answer}");
    assert!(answer.contains("its input to craft ended"), "{answer}");
}

#[test]
fn a_reading_host_sees_every_event_whole_up_to_the_result() {
    let bench = Bench::new();
    let mut child = delegated(&bench).stdin(Stdio::piped()).spawn().unwrap();
    let answer = drained(child.stdout.take().unwrap());
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let (kinds, result) = events_up_to_the_result(&mut stderr, || drop(child.stdin.take()));
    let mut rest = String::new();
    stderr.read_to_string(&mut rest).unwrap();
    let output = child.wait_with_output().unwrap();
    let answer = answer.join().unwrap();
    assert!(rest.is_empty(), "the result is the last event: {rest:?}");
    assert_eq!(result["verdict"], "INCOMPLETE", "{result}");
    assert_eq!(result["exit_code"], 1, "{result}");
    assert_eq!(result["finished"], false, "{result}");
    assert_eq!(result["says_next"], true, "the resume: {result}");
    let status = output.status;
    assert!(kinds.contains(&"log".to_owned()), "{kinds:?}");
    assert!(kinds.contains(&"task".to_owned()), "{kinds:?}");
    assert_eq!(status.code(), Some(1), "{status}\n{answer}");
    assert!(answer.contains("INCOMPLETE"), "{answer}");
    // The stream has the one writer: nothing of it reaches the answer (realm @nick/craft, node
    // #690).
    no_event("stdout", &answer);
}

/// What a host whose call returns once the run has begun waits for (realm @nick/craft, node
/// #1093): `prepare` as the gate begins, then the run directory, which a resume takes from then on.
#[test]
fn the_stream_says_when_the_run_is_taken_and_then_names_its_directory_before_any_task() {
    let bench = Bench::new();
    let mut child = delegated(&bench).stdin(Stdio::piped()).spawn().unwrap();
    let answer = drained(child.stdout.take().unwrap());
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let (named, before) = event_of(&mut stderr, "run_identified");
    let run = named["run"].as_str().unwrap().to_owned();
    assert!(
        std::path::Path::new(&run).join("state.json").exists(),
        "a resume takes it: {named}"
    );
    assert_eq!(
        named["repo"].as_str().map(std::path::Path::new),
        Some(bench.repo.canonicalize().unwrap().as_path())
    );
    let phases: Vec<&String> = before.iter().filter(|e| e.starts_with("phase")).collect();
    assert_eq!(phases, ["phase start", "phase prepare"], "{before:?}");
    assert!(!before.contains(&"task".to_owned()), "{before:?}");
    drop(child.stdin.take());
    let (kinds, result) = events_up_to_the_result(&mut stderr, || {});
    assert_eq!(result["run"], run.as_str());
    assert!(
        !kinds.contains(&"run_identified".to_owned()),
        "named once: {kinds:?}"
    );
    settled("the run", &mut child, Duration::from_secs(20));
    answer.join().unwrap();
    // A resume names the same directory once its step took the run: before, it may be refused.
    let mut child = resumed(&bench, &run).spawn().unwrap();
    let answer = drained(child.stdout.take().unwrap());
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let (named, before) = event_of(&mut stderr, "run_identified");
    assert_eq!(named["run"], run.as_str());
    assert_eq!(
        before.iter().filter(|e| e.starts_with("phase")).count(),
        1,
        "{before:?}"
    );
    assert!(before.contains(&"phase resume".to_owned()), "{before:?}");
    drop(child.stdin.take());
    let (kinds, _) = events_up_to_the_result(&mut stderr, || {});
    assert!(
        !kinds.contains(&"run_identified".to_owned()),
        "named once: {kinds:?}"
    );
    settled("the resume", &mut child, Duration::from_secs(20));
    answer.join().unwrap();
}

/// A review whose work was whole says so in its last event: here one that had nothing to review.
#[test]
fn a_real_review_s_last_event_says_it_finished() {
    let bench = Bench::new();
    fixture::nothing_to_review(&bench);
    let mut child = delegated(&bench).stdin(Stdio::piped()).spawn().unwrap();
    let answer = drained(child.stdout.take().unwrap());
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let (_, result) = events_up_to_the_result(&mut stderr, || drop(child.stdin.take()));
    let status = settled("the run", &mut child, Duration::from_secs(20));
    let answer = answer.join().unwrap();
    assert_eq!(status.code(), Some(0), "{answer}");
    assert_eq!(result["verdict"], "INCOMPLETE (empty diff)", "{result}");
    assert_eq!(result["finished"], true, "{result}");
    assert_eq!(result["says_next"], false, "{result}");
}

/// A stop while the gate runs: the run was taken but named no directory yet; its own answer, asking
/// for a fresh review, comes with the directory named and no resume of it.
#[test]
fn a_stop_during_the_gate_comes_after_the_run_was_taken_and_answers_with_a_fresh_start() {
    let bench = Bench::new();
    let tool = "#!/bin/sh\necho $$ > \"$(dirname \"$0\")/cargo.tmp\"; mv \"$(dirname \"$0\")/cargo.tmp\" \"$(dirname \"$0\")/cargo-pid\"\nexec sleep 300\n";
    common::write_executable(&bench.bin.join("cargo"), tool).unwrap();
    let mut cmd = bench.command("opencode", true);
    cmd.args(["--delegate", "--agents", "review-task", "--events", "json"]);
    let mut child = cmd.stdin(Stdio::piped()).spawn().unwrap();
    let answer = drained(child.stdout.take().unwrap());
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    loop {
        let (phase, before) = event_of(&mut stderr, "phase");
        assert!(!before.contains(&"run_identified".to_owned()), "{before:?}");
        if phase["name"] == "prepare" {
            break;
        }
    }
    fixture::wait_until("the gate's cargo started", Duration::from_secs(30), || {
        bench.bin.join("cargo-pid").exists()
    });
    fixture::signal(&child, "-TERM");
    let (named, _) = event_of(&mut stderr, "run_identified");
    settled("the run", &mut child, Duration::from_secs(60));
    let answer = answer.join().unwrap();
    assert!(answer.contains("Start a fresh review"), "{answer}");
    let (_, result) = events_up_to_the_result(&mut stderr, || {});
    assert_eq!(result["says_next"], true, "{result}");
    assert!(
        !answer.contains(named["run"].as_str().unwrap()),
        "the directory is no resume here: {answer}"
    );
    fixture::all_gone(&bench, &["cargo-pid"]);
}

/// A start refused on its arguments never said it was taken, nor named a directory.
#[test]
fn a_refused_start_is_neither_taken_nor_named() {
    let bench = Bench::new();
    for args in [&["--base", "no-such-ref"][..], &["--delta"]] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
        cmd.args(["review", "run", "--backend", "opencode", "--events", "json"])
            .args(["--delegate", "--agents", "review-task", "--no-recall"])
            .args(args)
            .arg("--cwd")
            .arg(&bench.repo)
            .arg("--craft-root")
            .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
            .env("HOME", &bench.home)
            .env("CRAFT_CODE_GRAPH", "")
            .env_remove("CRAFT_MEMORY")
            .stdin(Stdio::null());
        let out = cmd.output().unwrap();
        let answer = String::from_utf8_lossy(&out.stdout);
        assert!(
            answer.contains("review could not start"),
            "{args:?}: {answer}"
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(r#"{"type":"phase","name":"start"}"#));
        for never in ["run_identified", "prepare"] {
            assert!(!stderr.contains(never), "{args:?}: {never} in {stderr}");
        }
    }
}
