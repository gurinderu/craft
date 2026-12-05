//! A run's stderr read late, on Linux (realm @nick/craft, node #690): the stream full as the run
//! ends, and its reader coming after the answer but within the run's exit wait — a run that
//! returned without waiting for its writer leaves the stream without its result. One file for the
//! triage's and the audit's tests, each including it by `#[path]` beside `pipes.rs`.
#![expect(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    reason = "the test's helpers fail the test loudly, like the tests they serve"
)]

use std::io::{BufRead, BufReader, PipeReader, Read};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::pipes::{full_stderr, settled};

/// How long a run waits, once its answer is out, for the events it offered: `EXIT_WAIT` in
/// `cli/bin/craft/src/run/events.rs`.
const EXIT_WAIT: Duration = Duration::from_secs(2);
/// How long after the answer the reader comes: well past the moment a run that did not wait is
/// gone, and short of the exit wait by more than as much again.
const LATE: Duration = Duration::from_millis(500);
/// How soon after the answer the reader must come for its try to judge the run.
const JUDGED: Duration = EXIT_WAIT.saturating_sub(LATE);
/// How many runs a loaded machine may spoil before the test stops trying to judge.
const TRIES: u32 = 3;

/// The output of the run `start` makes, its stderr full before it began and read late: what a
/// reader in time would have had — the stream without its padding of blanks. The reader is judged
/// only when it came within `JUDGED` of seeing the answer, room left for the answer's
/// own way to the test and for the stream's writing; a try that came later says nothing of the
/// run, and another run is made, at most `TRIES` in all.
pub fn read_late<B>(what: &str, mut start: impl FnMut() -> (B, Command)) -> (B, Output) {
    for _ in 0..TRIES {
        let (bench, mut command) = start();
        let (unread, stderr) = full_stderr();
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
            .unwrap();
        // The command holds its own end of the stream: kept, the stream would never end.
        drop(command);
        if let Some(out) = once(what, &mut child, unread) {
            return (bench, out);
        }
    }
    panic!(
        "{what}: its reader came past the exit wait in each of {TRIES} tries — too loaded to judge"
    )
}

/// One run read late: its output, or `None` when the reader came too late to judge it.
fn once(what: &str, child: &mut Child, unread: PipeReader) -> Option<Output> {
    let (said, answer) = first_line(child.stdout.take().unwrap());
    // The answer is said once its result is offered, and the exit wait begins (`run/mod.rs`,
    // `ended`).
    let answered = said.recv_timeout(Duration::from_secs(60)).unwrap();
    std::thread::sleep(LATE.saturating_sub(answered.elapsed()));
    let (reading, stream) = let_in(unread);
    reading.recv().unwrap();
    let came = answered.elapsed();
    let gone = child.try_wait().unwrap().is_some();
    let status = settled(what, child, Duration::from_secs(20));
    let answer = answer.join().unwrap();
    let stream = stream.join().unwrap();
    if came >= JUDGED {
        return None;
    }
    assert!(
        !stream.is_empty(),
        "the result never reached the reader, {came:?} after the answer (the run gone by then: \
         {gone}): {status}\n{answer}"
    );
    Some(Output {
        status,
        stdout: answer.into_bytes(),
        stderr: stream.into_bytes(),
    })
}

/// `out` on a thread of its own: it tells the receiver when its first line was in, then reads the
/// rest; the thread's answer is the whole text.
fn first_line(out: impl Read + Send + 'static) -> (Receiver<Instant>, JoinHandle<String>) {
    let (tell, told) = channel();
    let text = std::thread::spawn(move || {
        let mut out = BufReader::new(out);
        let mut text = String::new();
        out.read_line(&mut text).unwrap();
        let _told = tell.send(Instant::now());
        out.read_to_string(&mut text).unwrap();
        text
    });
    (told, text)
}

/// `unread` to its end on a thread of its own, which says when it begins, so the writer the full
/// pipe holds is let in while the child is awaited. Its padding of blanks goes; what the writer
/// held is the answer.
fn let_in(mut unread: PipeReader) -> (Receiver<()>, JoinHandle<String>) {
    let (tell, told) = channel();
    let stream = std::thread::spawn(move || {
        let _told = tell.send(());
        let mut stream = Vec::new();
        unread.read_to_end(&mut stream).unwrap();
        let stream = String::from_utf8_lossy(&stream);
        stream.trim_start_matches(' ').to_owned()
    });
    (told, stream)
}
