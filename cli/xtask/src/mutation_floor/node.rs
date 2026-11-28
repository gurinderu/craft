//! One bounded run of node: its output read while it runs, the run stopped once it outlasts its time, so a config
//! that never lets node exit fails the check instead of hanging the gate.

use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How a finished run ended and what it printed.
pub struct Ran {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Reads a pipe to its end on a thread of its own, so a full pipe never stalls the child.
fn drain(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = pipe {
            pipe.read_to_end(&mut buf)?;
        }
        Ok(buf)
    })
}

fn joined(reader: JoinHandle<io::Result<Vec<u8>>>) -> Result<Vec<u8>, String> {
    match reader.join() {
        Ok(Ok(buf)) => Ok(buf),
        Ok(Err(e)) => Err(format!("node's output could not be read: {e}")),
        Err(_) => Err("the reader of node's output panicked".to_owned()),
    }
}

/// Stops the child; the run already failed, so how the stop went is not reported.
fn stop(child: &mut Child) {
    if child.kill().is_ok() {
        drop(child.wait());
    }
}

/// Runs `cmd` for at most `within`; why not, when it did not start, could not be waited for or outlasted `within`.
pub fn run(cmd: &mut Command, within: Duration) -> Result<Ran, String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("node did not start: {e}"))?;
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let deadline = Instant::now() + within;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                stop(&mut child);
                return Err(format!(
                    "node did not finish within {within:?} and was stopped"
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(e) => {
                stop(&mut child);
                return Err(format!("node could not be waited for: {e}"));
            }
        }
    };
    Ok(Ran {
        status,
        stdout: joined(out)?,
        stderr: joined(err)?,
    })
}
