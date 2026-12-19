//! Reading the bound `http://127.0.0.1:<port>` address from `opencode serve`'s startup output
//! while draining both stdout and stderr so neither pipe can fill and deadlock the server.

use std::io;

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::task::JoinHandle;

/// Maximum diagnostic bytes retained from each stream during startup, and per-line buffer cap.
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

/// Extracts `http://127.0.0.1:<port>` anchored immediately after a case-insensitive
/// `"listening on "` prefix, rejecting non-root paths such as `/mcp` or `/api`.
#[must_use]
pub(super) fn parse_url(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some((_, after)) = rest.split_once("listening on http://127.0.0.1:") {
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        let tail = after.strip_prefix(&digits).unwrap_or("");
        let after_slash = tail.strip_prefix('/').unwrap_or(tail);
        let valid_boundary = after_slash.chars().next().is_none_or(|c| {
            matches!(c, '\r' | '\n' | '\x1b' | ')' | ',' | ';') || c.is_whitespace()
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

/// Cancel-safe, bounded line reader: retains partial bytes in `buf` across `tokio::select!`
/// cancellations and only yields & clears once `\n` or EOF is reached.
struct LineStream<R> {
    reader: BufReader<R>,
    buf: Vec<u8>,
    truncated: bool,
    done: bool,
}

impl<R: AsyncRead + Unpin> LineStream<R> {
    fn new(inner: R) -> Self {
        Self {
            reader: BufReader::new(inner),
            buf: Vec::new(),
            truncated: false,
            done: false,
        }
    }

    async fn read_line_capped(&mut self) -> io::Result<Option<String>> {
        loop {
            let chunk = self.reader.fill_buf().await?;
            if chunk.is_empty() {
                if self.buf.is_empty() {
                    return Ok(None);
                }
                self.truncated = false;
                return Ok(Some(
                    String::from_utf8_lossy(&std::mem::take(&mut self.buf)).into_owned(),
                ));
            }
            let (take, found_nl) = match chunk.iter().position(|&b| b == b'\n') {
                Some(pos) => (pos + 1, true),
                None => (chunk.len(), false),
            };
            if !self.truncated {
                let room = DIAGNOSTIC_CAP.saturating_sub(self.buf.len());
                let keep = take.min(room);
                if let Some(slice) = chunk.get(..keep) {
                    self.buf.extend_from_slice(slice);
                }
                if keep < take {
                    self.truncated = true;
                }
            }
            self.reader.consume(take);
            if found_nl {
                self.truncated = false;
                return Ok(Some(
                    String::from_utf8_lossy(&std::mem::take(&mut self.buf)).into_owned(),
                ));
            }
        }
    }

    async fn next_line(&mut self) -> Option<String> {
        if let Ok(Some(line)) = self.read_line_capped().await {
            Some(line)
        } else {
            self.done = true;
            None
        }
    }
}

/// Reads `stdout` and `stderr` concurrently until `opencode serve` prints its bound loopback URL
/// or both streams close.
pub(super) async fn await_url<O, E>(
    stdout: O,
    stderr: E,
    output: &mut StartupOutput,
) -> Option<Bound>
where
    O: AsyncRead + Unpin + Send + 'static,
    E: AsyncRead + Unpin + Send + 'static,
{
    let mut out = LineStream::new(stdout);
    let mut err = LineStream::new(stderr);

    while !(out.done && err.done) {
        let line = tokio::select! {
            line = out.next_line(), if !out.done => {
                if let Some(ref text) = line {
                    push_capped(&mut output.stdout, text);
                }
                line
            }
            line = err.next_line(), if !err.done => {
                if let Some(ref text) = line {
                    push_capped(&mut output.stderr, text);
                }
                line
            }
        };
        if let Some(line) = line
            && let Some(url) = parse_url(&line)
        {
            let drains = [spawn_drain(out.reader), spawn_drain(err.reader)];
            return Some(Bound { url, drains });
        }
    }
    None
}
