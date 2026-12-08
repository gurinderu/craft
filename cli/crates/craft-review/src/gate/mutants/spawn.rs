//! One command of the worker run to its end under its budget (realm @nick/craft, node #648): in a
//! session of its own, so one stop of its group reaches every test it runs; stopped past the
//! budget counted from the worker's start, or once the join asks by writing `stop` — only the
//! worker signals it, holding it as its child, so no process id is signalled after another took it.

use std::fs::File;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::worker::STOP;

/// How often the running command is checked for having exited or being asked to stop.
const POLL: Duration = Duration::from_millis(200);

/// The worker's budget: counted from `start`, its `stop` file asked for in `dir`.
pub(super) struct Clock<'a> {
    pub dir: &'a Path,
    pub start: Instant,
    pub budget: Duration,
}

impl Clock<'_> {
    /// The time left of the budget.
    pub fn left(&self) -> Duration {
        self.budget.saturating_sub(self.start.elapsed())
    }
}

/// How a command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ended {
    Exited(Option<i32>),
    /// Its program is not there.
    Missing,
    /// The budget ran out after this many seconds.
    TimedOut(u64),
    /// The join asked it to stop.
    Stopped,
    /// It could not be started or watched, and why.
    Broken(String),
}

/// Runs `cmd` (`program`) to its end, its standard output and error written to `logs`.
pub(super) fn run(
    mut cmd: Command,
    program: &str,
    logs: (&Path, &Path),
    clock: &Clock<'_>,
) -> Ended {
    let (Ok(o), Ok(e)) = (File::create(logs.0), File::create(logs.1)) else {
        return Ended::Broken("its log files could not be created".into());
    };
    cmd.stdin(Stdio::null()).stdout(o).stderr(e);
    crate::cancel::detached(&mut cmd);
    match cmd.spawn() {
        Ok(child) => watch(child, clock),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ended::Missing,
        Err(e) => Ended::Broken(format!("{program} could not start: {e}")),
    }
}

fn watch(mut child: std::process::Child, clock: &Clock<'_>) -> Ended {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ended::Exited(status.code()),
            Ok(None) if clock.dir.join(STOP).exists() => {
                crate::cancel::kill_group(&mut child);
                return Ended::Stopped;
            }
            Ok(None) if clock.start.elapsed() >= clock.budget => {
                crate::cancel::kill_group(&mut child);
                return Ended::TimedOut(clock.start.elapsed().as_secs());
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(e) => return Ended::Broken(e.to_string()),
        }
    }
}
