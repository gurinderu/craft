//! One agent subprocess: started in a process group of its own ([`crate::process_group`]), its
//! input written to stdin and closed, and everything it printed collected when it exits. Every
//! backend that runs a host CLI goes through it.

use std::io;
use std::path::Path;
use std::process::{Output, Stdio};

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};

use crate::process_group::{self, GroupGuard};
use crate::{AgentError, Spent};

/// What one subprocess is started as.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spawn<'a> {
    pub(crate) program: &'a Path,
    pub(crate) args: &'a [String],
    pub(crate) cwd: &'a Path,
    /// Variables set on top of craft's own environment.
    pub(crate) env: &'a [(String, String)],
    pub(crate) stdin: &'a [u8],
}

fn start(spawn: Spawn<'_>) -> Result<Child, AgentError> {
    let mut command = Command::new(spawn.program);
    command
        .args(spawn.args)
        .current_dir(spawn.cwd)
        .envs(spawn.env.iter().map(|(k, v)| (k, v)))
        // A task is no user's session: it takes no retro offer from the session-start hook, nor
        // spends the day's (realm @nick/craft, node #658).
        .env("CRAFT_RETRO_HOOK", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    process_group::isolate(&mut command);
    command.spawn().map_err(|source| AgentError::Spawn {
        command: spawn.program.display().to_string(),
        source,
    })
}

/// Runs the subprocess to its exit, feeding stdin concurrently with draining stdout and stderr so
/// large stdin payloads cannot deadlock against a child writing output while reading stdin.
/// Dropping the future (a timeout, a stop) stops its group.
pub(crate) async fn output(spawn: Spawn<'_>) -> Result<Output, AgentError> {
    let mut child = start(spawn)?;
    let _group = GroupGuard::new(child.id());
    let stdin = child.stdin.take();
    let ((), out) = tokio::try_join!(feed(stdin, spawn.stdin), child.wait_with_output())?;
    Ok(out)
}

enum CollectError {
    Io(io::Error),
    Abort(&'static str),
}

impl From<io::Error> for CollectError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Drain both pipes while feeding stdin. On any overflow drop the entire attempt,
/// including the group guard, without waiting for another byte or the child's exit.
/// If `abort_stderr` matches incoming stderr bytes, immediately SIGKILL the
/// process group, reap the child, and return `AgentError::Quit` with its static reason.
pub(crate) async fn bounded_output(
    spawn: Spawn<'_>,
    stdout_limit: usize,
    stderr_limit: usize,
    event_limit: usize,
    abort_stderr: impl FnMut(&[u8]) -> Option<&'static str>,
) -> Result<Output, AgentError> {
    let mut child = start(spawn)?;
    let mut group = GroupGuard::new(child.id());
    let stdin = child.stdin.take();
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("missing stdout"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| io::Error::other("missing stderr"))?;
    let joined = tokio::try_join!(
        async { feed(stdin, spawn.stdin).await.map_err(CollectError::Io) },
        collect(stdout, stdout_limit, "stdout", Some(event_limit), |_| None),
        collect(stderr, stderr_limit, "stderr", None, abort_stderr),
        async { child.wait().await.map_err(CollectError::Io) },
    );
    match joined {
        Ok(((), stdout, stderr, status)) => Ok(Output {
            status,
            stdout,
            stderr,
        }),
        Err(CollectError::Io(err)) => Err(err.into()),
        Err(CollectError::Abort(reason)) => {
            group.kill_now();
            #[cfg(not(unix))]
            let _killed = child.start_kill();
            let _status = child.wait().await;
            Err(AgentError::Quit {
                code: None,
                stderr: reason.to_owned(),
                stdout: String::new(),
                errors: Vec::new(),
                marks: Vec::new(),
                spent: Box::default(),
            })
        }
    }
}

async fn collect(
    pipe: impl AsyncRead + Unpin,
    limit: usize,
    stream: &str,
    event_limit: Option<usize>,
    mut abort: impl FnMut(&[u8]) -> Option<&'static str>,
) -> Result<Vec<u8>, CollectError> {
    let mut reader = BufReader::new(pipe);
    let mut data = Vec::new();
    let mut event = 0;
    loop {
        let chunk = reader.fill_buf().await?;
        if chunk.is_empty() {
            return Ok(data);
        }
        if data.len() + chunk.len() > limit {
            return Err(overflow(stream, limit).into());
        }
        if let Some(max) = event_limit {
            for part in chunk.split_inclusive(|&b| b == b'\n') {
                let line = part.strip_suffix(b"\n");
                event += line.unwrap_or(part).len();
                if event > max {
                    return Err(overflow("event", max).into());
                }
                if line.is_some() {
                    event = 0;
                }
            }
        }
        data.extend_from_slice(chunk);
        let aborted = abort(chunk);
        let n = chunk.len();
        reader.consume(n);
        if let Some(reason) = aborted {
            return Err(CollectError::Abort(reason));
        }
    }
}

fn overflow(what: &str, limit: usize) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{what} exceeded {limit} byte limit"),
    )
}

/// Writes the input and drops stdin, so the child sees its end.
async fn feed(stdin: Option<ChildStdin>, input: &[u8]) -> io::Result<()> {
    if let Some(mut stdin) = stdin {
        // A child that exits without reading its input breaks the pipe; its exit status and
        // stderr say why, so the broken pipe is not the error reported.
        let feeding = async {
            stdin.write_all(input).await?;
            stdin.shutdown().await
        };
        if let Err(e) = feeding.await
            && e.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(e);
        }
    }
    Ok(())
}

/// A failed exit as the error that keeps both streams: what a host CLI says of a missing login or
/// a usage limit may be on either.
pub(crate) fn quit(output: &Output) -> AgentError {
    AgentError::Quit {
        code: output.status.code(),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        stdout: String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        errors: Vec::new(),
        marks: Vec::new(),
        spent: Box::default(),
    }
}

/// A clean exit that left no answer, both streams kept for what the process last said, and what
/// its host said it spent.
pub(crate) fn no_answer(output: &Output, spent: Spent) -> AgentError {
    AgentError::NoAnswer {
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        stdout: String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        spent,
    }
}
