//! A child's stderr read line by line with a bound on each line: a run that stops writing fails its
//! test once the bound passes, its process killed, rather than hanging the test until CI's own
//! limit. One file for the triage's and the audit's tests, each including it by `#[path]`.
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "the test's helpers fail the test loudly, like the tests they serve"
)]

use std::io::{BufRead, BufReader};
use std::process::Child;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

/// How long a line is waited for: far past what a delegated run takes between two events on a
/// loaded host, far short of CI's limit.
pub const LINE_WAIT: Duration = Duration::from_secs(60);

/// The lines of a child's stderr, each waited for up to [`LINE_WAIT`].
pub struct Lines<'a> {
    lines: Receiver<std::io::Result<String>>,
    child: &'a mut Child,
}

/// The lines of `child`'s stderr, which it takes; `child` is killed and reaped when a line does not
/// come in time or cannot be read, and the test fails.
///
/// # Panics
/// When `child`'s stderr was not piped.
pub fn lines_within(child: &mut Child) -> Lines<'_> {
    let stderr = child.stderr.take().expect("the child's stderr is piped");
    let (tx, lines) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    Lines { lines, child }
}

impl Iterator for Lines<'_> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let why = match self.lines.recv_timeout(LINE_WAIT) {
            Ok(Ok(line)) => return Some(line),
            Err(RecvTimeoutError::Disconnected) => return None,
            Ok(Err(e)) => format!("its stderr could not be read: {e}"),
            Err(RecvTimeoutError::Timeout) => format!("it wrote no line for {LINE_WAIT:?}"),
        };
        let _killed = self.child.kill();
        let _reaped = self.child.wait();
        panic!("the run was killed: {why}");
    }
}
