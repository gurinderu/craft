//! Capture the matcher's subprocess output under one deadline and one combined byte limit.

use std::io::{self, ErrorKind, Read};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
enum Stream {
    Stdout,
    Stderr,
}

type Chunk = io::Result<(Stream, Vec<u8>)>;

fn drain(
    mut pipe: impl Read + Send + 'static,
    stream: Stream,
    tx: SyncSender<Chunk>,
) -> io::Result<()> {
    thread::Builder::new().spawn(move || {
        loop {
            let mut buf = vec![0; 8192];
            match pipe.read(&mut buf) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => {
                    drop(tx.send(Err(e)));
                    break;
                }
                Ok(n) => {
                    buf.truncate(n);
                    if tx.send(Ok((stream, buf))).is_err() || n == 0 {
                        break;
                    }
                }
            }
        }
    })?;
    Ok(())
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or_else(|| ErrorKind::TimedOut.into())
}

fn collect(child: &mut Child, deadline: Instant, mut remaining_bytes: usize) -> io::Result<Output> {
    // Backpressure bounds queued chunks; the waiter alone owns the accumulated bytes. A descendant
    // can keep a pipe open, so never join its reader on a failure.
    let (tx, rx) = mpsc::sync_channel(2);
    let mut pipes = 1;
    if let Some(pipe) = child.stderr.take() {
        drain(pipe, Stream::Stderr, tx.clone())?;
        pipes += 1;
    }
    drain(
        child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("stdout was not piped"))?,
        Stream::Stdout,
        tx,
    )?;
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    while pipes != 0 {
        let (stream, bytes) = rx
            .recv_timeout(remaining(deadline)?)
            .map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => ErrorKind::TimedOut,
                mpsc::RecvTimeoutError::Disconnected => ErrorKind::UnexpectedEof,
            })??;
        if bytes.is_empty() {
            pipes -= 1;
            continue;
        }
        remaining_bytes = remaining_bytes.checked_sub(bytes.len()).ok_or_else(|| {
            io::Error::new(
                ErrorKind::FileTooLarge,
                "command output exceeded its byte limit",
            )
        })?;
        match stream {
            Stream::Stdout => &mut stdout,
            Stream::Stderr => &mut stderr,
        }
        .extend(bytes);
    }
    loop {
        let left = remaining(deadline)?;
        if let Some(status) = child.try_wait()? {
            return Ok(Output {
                status,
                stdout,
                stderr,
            });
        }
        thread::sleep(left.min(Duration::from_millis(5)));
    }
}

pub(super) fn output(cmd: &mut Command, timeout: Duration, max_bytes: usize) -> io::Result<Output> {
    let deadline = Instant::now() + timeout;
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
    let result = collect(&mut child, deadline, max_bytes);
    if result.is_err() {
        child.kill()?;
        child.wait()?;
    }
    result
}

#[cfg(all(unix, test))]
mod tests;
