//! Reading the bound `http://127.0.0.1:<port>` address from `opencode serve`'s startup output
//! while draining both stdout and stderr so neither pipe can fill and deadlock the server.

use std::io;

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{ChildStderr, ChildStdout};
use tokio::task::JoinHandle;

/// Maximum diagnostic bytes retained from each stream during startup.
const DIAGNOSTIC_CAP: usize = 16 * 1024;

/// What was captured on startup before the server closed its output without printing a URL.
#[derive(Debug, Default)]
pub(super) struct StartupOutput {
    pub(super) stdout: String,
    pub(super) stderr: String,
}

/// The bound URL and the background tasks keeping the server's pipes drained.
pub(super) struct Bound {
    pub(super) url: String,
    pub(super) drains: [JoinHandle<()>; 2],
}

/// Extracts `http://127.0.0.1:<port>` from a line emitted by `opencode serve`.
#[must_use]
pub(super) fn parse_url(line: &str) -> Option<String> {
    let mut rest = line;
    while let Some((_, after)) = rest.split_once("http://127.0.0.1:") {
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        let tail = after.strip_prefix(&digits).unwrap_or("");
        let valid_boundary = tail.chars().next().is_none_or(|c| {
            matches!(c, '/' | '\r' | '\n' | '\x1b' | ')' | ',' | ';') || c.is_whitespace()
        });
        if valid_boundary
            && let Ok(port) = digits.parse::<u16>()
            && port > 0
        {
            return Some(format!("http://127.0.0.1:{port}"));
        }
        rest = after;
    }
    None
}

fn push_capped(buf: &mut String, line: &str) {
    let trimmed = line.trim();
    if trimmed.is_empty() || buf.len() >= DIAGNOSTIC_CAP {
        return;
    }
    if !buf.is_empty() {
        buf.push('\n');
    }
    for ch in trimmed.chars() {
        if buf.len() + ch.len_utf8() > DIAGNOSTIC_CAP {
            break;
        }
        buf.push(ch);
    }
}

fn spawn_drain<R: AsyncRead + Unpin + Send + 'static>(mut reader: BufReader<R>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let _bytes = tokio::io::copy(&mut reader, &mut tokio::io::sink()).await;
    })
}

async fn next_line<R: AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
    buf: &mut Vec<u8>,
) -> io::Result<Option<String>> {
    buf.clear();
    let n = reader.read_until(b'\n', buf).await?;
    if n == 0 {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(buf).into_owned()))
}

/// Reads `stdout` and `stderr` concurrently until `opencode serve` prints its bound loopback URL
/// or both streams close.
pub(super) async fn await_url(
    stdout: ChildStdout,
    stderr: ChildStderr,
    output: &mut StartupOutput,
) -> Result<Bound, ()> {
    let mut out_reader = BufReader::new(stdout);
    let mut err_reader = BufReader::new(stderr);
    let mut out_buf = Vec::new();
    let mut err_buf = Vec::new();
    let (mut out_done, mut err_done) = (false, false);

    while !(out_done && err_done) {
        let line = tokio::select! {
            res = next_line(&mut out_reader, &mut out_buf), if !out_done => {
                if let Ok(Some(line)) = res {
                    push_capped(&mut output.stdout, &line);
                    Some(line)
                } else {
                    out_done = true;
                    None
                }
            }
            res = next_line(&mut err_reader, &mut err_buf), if !err_done => {
                if let Ok(Some(line)) = res {
                    push_capped(&mut output.stderr, &line);
                    Some(line)
                } else {
                    err_done = true;
                    None
                }
            }
        };
        if let Some(line) = line
            && let Some(url) = parse_url(&line)
        {
            let drains = [spawn_drain(out_reader), spawn_drain(err_reader)];
            return Ok(Bound { url, drains });
        }
    }
    Err(())
}
