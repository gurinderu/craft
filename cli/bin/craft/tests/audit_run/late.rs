#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! The audit's two ends when its stderr is read late (realm @nick/craft, node #690): the stream is
//! full as the run ends, and the result still reaches the reader once it reads — a run that returned
//! without waiting for its writer would leave the result unwritten. A refusal before anything ran
//! ends that way, and so does the outcome of a pass that ran.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Output, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use super::fixture::{Bench, result, stdout};
use super::pipes::{full_stderr, settled};

#[test]
fn a_refused_audit_whose_stderr_is_full_still_gives_its_result_to_a_late_reader() {
    let b = Bench::new();
    let (mut child, unread) = over_a_full_stderr(&b, "codex", "ok", &["--path", "nowhere"]);
    let out = read_late(&mut child, unread);
    let answer = stdout(&out);
    assert!(
        answer.starts_with("Audit refused: "),
        "{}\n{answer}",
        out.status
    );
    assert_eq!(out.status.code(), Some(2), "{answer}");
    let event = result(&out);
    assert_eq!(event["exit_code"], 2, "{event}");
    assert!(event["run"].is_null(), "{event}");
}

#[test]
fn a_pass_that_ran_whose_stderr_is_full_still_gives_its_result_to_a_late_reader() {
    let b = Bench::new();
    let (mut child, unread) = over_a_full_stderr(&b, "codex", "unjudged", &[]);
    let out = read_late(&mut child, unread);
    let answer = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{answer}");
    assert!(answer.contains("The audit is INCOMPLETE."), "{answer}");
    let event = result(&out);
    assert_eq!(event["exit_code"], 1, "{event}");
    assert_eq!(event["unjudged"], 1, "{event}");
    // The pass ran: its tasks went to the host. What it answered is the event's: one finding was
    // left unjudged.
    assert!(!b.calls().is_empty());
}

/// The bench's audit on `backend` in `mode` with `extra`, started over a stderr full before it
/// began: its stdout and stdin piped, the stream's read end left unread for the late reader.
fn over_a_full_stderr(
    b: &Bench,
    backend: &str,
    mode: &str,
    extra: &[&str],
) -> (Child, std::io::PipeReader) {
    let (unread, stderr) = full_stderr();
    let child = b
        .command(backend, mode)
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(stderr)
        .spawn()
        .unwrap();
    (child, unread)
}

/// The audit's end as a reader that comes to its stderr late has it: once the answer is on stdout
/// its result is offered; the stream is let in within the exit wait, then the child is awaited.
/// What comes back is the run's output as a reader that read in time would have it — the stream
/// without its padding of blanks.
fn read_late(child: &mut Child, unread: std::io::PipeReader) -> Output {
    let (said, answer) = first_line(child.stdout.take().unwrap());
    // The answer is said, so its result is offered — to a writer the full stderr holds.
    said.recv_timeout(Duration::from_secs(60)).unwrap();
    // The reader is late: within the exit wait, not past it.
    std::thread::sleep(Duration::from_millis(500));
    let stream = let_in(unread);
    let status = settled("the audit", child, Duration::from_secs(20));
    let answer = answer.join().unwrap();
    let stream = stream.join().unwrap();
    assert!(
        !stream.is_empty(),
        "the result never reached the reader: {status}\n{answer}"
    );
    Output {
        status,
        stdout: answer.into_bytes(),
        stderr: stream.into_bytes(),
    }
}

/// `out` on a thread of its own: it tells the receiver once its first line is in, then reads the
/// rest; the thread's answer is the whole text.
fn first_line(out: impl Read + Send + 'static) -> (Receiver<()>, JoinHandle<String>) {
    let (tell, told) = channel();
    let text = std::thread::spawn(move || {
        let mut out = BufReader::new(out);
        let mut text = String::new();
        out.read_line(&mut text).unwrap();
        let _told = tell.send(());
        out.read_to_string(&mut text).unwrap();
        text
    });
    (told, text)
}

/// `unread` to its end on a thread of its own, so the writer the full pipe holds is let in while
/// the child is awaited. Its padding of blanks goes; what the writer held is the answer.
fn let_in(mut unread: std::io::PipeReader) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut stream = Vec::new();
        unread.read_to_end(&mut stream).unwrap();
        let stream = String::from_utf8_lossy(&stream);
        stream.trim_start_matches(' ').to_owned()
    })
}
