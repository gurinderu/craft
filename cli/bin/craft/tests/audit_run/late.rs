#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! The audit's end when its stderr is read late (realm @nick/craft, node #690): the stream is full
//! as the run ends, and the result still reaches the reader once it reads — a run that returned
//! without waiting for its writer would leave the result unwritten.

use std::io::{BufRead, BufReader, Read};
use std::process::{Output, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use super::fixture::{Bench, result};
use super::pipes::{full_stderr, settled};

#[test]
fn a_late_reader_still_gets_the_result() {
    let b = Bench::new();
    let (unread, stderr) = full_stderr();
    let mut child = b
        .command("codex", "ok")
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .args(["--path", "nowhere"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(stderr)
        .spawn()
        .unwrap();
    let (said, answer) = first_line(child.stdout.take().unwrap());
    // The answer is said, so its result is offered — to a writer the full stderr holds.
    said.recv_timeout(Duration::from_secs(10)).unwrap();
    // The reader is late: within the exit wait, not past it.
    std::thread::sleep(Duration::from_millis(500));
    let stream = let_in(unread);
    let status = settled("the audit", &mut child, Duration::from_secs(20));
    let answer = answer.join().unwrap();
    assert!(answer.starts_with("Audit refused: "), "{status}\n{answer}");
    assert_eq!(status.code(), Some(2), "{status}\n{answer}");
    let stream = stream.join().unwrap();
    assert!(
        !stream.is_empty(),
        "the result never reached the reader: {status}\n{answer}"
    );
    let event = result(&Output {
        status,
        stdout: answer.into_bytes(),
        stderr: stream.into_bytes(),
    });
    assert_eq!(event["exit_code"], 2, "{event}");
    assert!(event["run"].is_null(), "{event}");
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
