//! A gate tool as the binary runs it: in its own session (a process group of its own, no
//! terminal), its output in files of the run's `gate/` directory (a lint run prints megabytes,
//! past a pipe's buffer), every command bounded by what is left of the gate's one budget — a
//! command the budget cuts is killed with its group and reads as an unestablished signal, never a
//! failure (`GATE_TIME_BUDGET`); one the budget never let start is named so, with the runs that
//! spent it, never as a run cut after no time (realm @nick/craft, node #898). Tools may run side by
//! side from several threads. The group is killed by craft, not with it: a craft killed from
//! outside leaves a running tool behind, unless the stop reached craft first as a [`Cancel`]
//! (`craft review run`'s stopping signal), which kills the tool's group and starts no other.

use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::cancel::{Cancel, STOPPED, detached, kill_group};

#[cfg(test)]
mod not_started_tests;
mod spent;
#[cfg(test)]
mod spent_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tty_tests;

/// How often a running tool is checked for having exited.
const POLL: Duration = Duration::from_millis(50);

/// Less than this left of the budget once a run has spent some, a tool is not started: it would be
/// cut before it could answer, and read as a run cut after no time (realm @nick/craft, node #898).
/// Half the budget when that is less, so the first run of a short budget still starts.
const START_MIN: Duration = Duration::from_secs(1);

/// What running a tool came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ran {
    /// It exited: success, its code (`None` killed by a signal), its stdout and its stderr.
    Exited {
        ok: bool,
        code: Option<i32>,
        out: String,
        err: String,
    },
    /// No such program on the PATH (a working directory that is gone is [`Ran::Broken`]).
    Missing,
    /// The budget ran out before it exited: after how long it ran.
    TimedOut(Duration),
    /// The budget was spent before it could start: by what, in one line.
    NotStarted(String),
    /// It could not be started or its output read.
    Broken(String),
}

impl Ran {
    /// Whether the tool could not be invoked because it is missing or unstartable (not timed out,
    /// budget-exhausted, or stopped by cancellation), so no local build could take place.
    pub(in crate::gate) const fn unstartable(&self, cancelled: bool) -> bool {
        if cancelled {
            return false;
        }
        match self {
            Self::Missing | Self::Broken(_) => true,
            Self::Exited { .. } | Self::TimedOut(_) | Self::NotStarted(_) => false,
        }
    }
}

/// The tools of one gate: where they run from and until when.
#[derive(Debug)]
pub(crate) struct Runner {
    deadline: Instant,
    budget: Duration,
    /// The PATH the tools are looked up on, when not craft's own.
    path: Option<OsString>,
    dir: PathBuf,
    count: AtomicUsize,
    /// What spent the budget.
    spent: spent::Spent,
    /// A stop asked of the run: the tool running is killed with its group, no other starts.
    cancel: Cancel,
}

impl Runner {
    pub(crate) fn new(budget: Duration, path: Option<OsString>, dir: PathBuf) -> Self {
        Self {
            deadline: Instant::now() + budget,
            budget,
            path,
            dir,
            count: AtomicUsize::new(0),
            spent: spent::Spent::default(),
            cancel: Cancel::default(),
        }
    }

    /// This runner, its tools stopped once `cancel` is.
    #[must_use]
    pub(crate) fn stopped_by(self, cancel: Cancel) -> Self {
        Self { cancel, ..self }
    }

    /// What is left of the budget.
    pub(crate) fn left(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }

    /// Whether a stop was asked of the run.
    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// The stop token bounding this runner's tools.
    pub(crate) const fn cancel(&self) -> &Cancel {
        &self.cancel
    }

    /// When this runner's budget runs out.
    pub(crate) const fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Whether `left` is too short to start a tool without cutting it at once.
    fn too_short(&self, left: Duration) -> bool {
        left.is_zero() || left < START_MIN.min(self.budget / 2)
    }

    /// Whether the runner may start another tool: not cancelled, and enough of the budget remains
    /// that a tool will not be cut at once (the same gate [`Self::launch`] applies).
    pub(crate) fn can_start(&self) -> bool {
        !self.cancel.is_cancelled() && !self.too_short(self.left())
    }

    /// Runs `program args` in `cwd` within what is left of the budget.
    pub(crate) fn run(&self, cwd: &Path, program: &str, args: &[&str]) -> Ran {
        self.run_within(cwd, program, args, Duration::MAX)
    }

    /// Runs `program args` in `cwd` within what is left of the budget, the caller's `unset`
    /// variables left out of its environment.
    pub(crate) fn run_without(
        &self,
        cwd: &Path,
        program: &str,
        args: &[&str],
        unset: &[&str],
    ) -> Ran {
        self.launch(cwd, program, args, Duration::MAX, unset)
    }

    /// Runs `program args` in `cwd` within `cap` or what is left of the budget, whichever is less.
    pub(crate) fn run_within(
        &self,
        cwd: &Path,
        program: &str,
        args: &[&str],
        cap: Duration,
    ) -> Ran {
        self.launch(cwd, program, args, cap, &[])
    }

    fn launch(
        &self,
        cwd: &Path,
        program: &str,
        args: &[&str],
        cap: Duration,
        unset: &[&str],
    ) -> Ran {
        if self.cancel.is_cancelled() {
            return Ran::Broken(STOPPED.into());
        }
        let left = self.left();
        let limit = left.min(cap);
        if limit.is_zero() || self.too_short(left) {
            return Ran::NotStarted(self.spent.said(self.budget));
        }
        let n = self.count.fetch_add(1, Ordering::Relaxed) + 1;
        // A program named by its path is logged by its file name.
        let name = Path::new(program)
            .file_name()
            .map_or(program.into(), |n| n.to_string_lossy());
        let (out, err) = (
            self.dir.join(format!("{n}-{name}.out")),
            self.dir.join(format!("{n}-{name}.err")),
        );
        let child = craft_store::home_dir::create_dir_all(&self.dir)
            .and_then(|()| Ok((File::create(&out)?, File::create(&err)?)))
            .map_err(|e| Spawn::Other(e.to_string()))
            .and_then(|(o, e)| self.spawn(cwd, program, args, unset, o, e));
        let child = match child {
            Ok(c) => c,
            Err(Spawn::Missing) => return Ran::Missing,
            Err(Spawn::Other(e)) => return Ran::Broken(e),
        };
        let began = Instant::now();
        let ran = wait(child, limit, &self.cancel, (&out, &err));
        self.spent.ran(program, args, began.elapsed());
        ran
    }

    fn spawn(
        &self,
        cwd: &Path,
        program: &str,
        args: &[&str],
        unset: &[&str],
        out: File,
        err: File,
    ) -> Result<Child, Spawn> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .current_dir(cwd)
            .env("CARGO_TERM_COLOR", "never")
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err);
        if let Some(p) = &self.path {
            cmd.env("PATH", p);
        }
        for var in unset {
            cmd.env_remove(var);
        }
        // No terminal (realm @nick/craft, node #545): a tool that would ask on one (cargo fetching
        // over ssh) fails at once. Its environment is the caller's: the reviewed project's own,
        // less what its runner names in `unset`.
        detached(&mut cmd);
        cmd.spawn().map_err(|e| {
            // A working directory that is gone fails the spawn as NotFound too: that is no
            // missing program, and saying so would send its reader after the wrong cause.
            if e.kind() != std::io::ErrorKind::NotFound {
                Spawn::Other(format!("{program} could not start: {e}"))
            } else if !cwd.is_dir() {
                Spawn::Other(format!(
                    "{program} could not start: its working directory {} does not exist",
                    cwd.display()
                ))
            } else {
                Spawn::Missing
            }
        })
    }
}

/// Why a tool did not start.
enum Spawn {
    Missing,
    Other(String),
}

/// Waits for `child` at most `limit`, killing its group past it or once `cancel` is; its output
/// read from the files.
fn wait(mut child: Child, limit: Duration, cancel: &Cancel, (out, err): (&Path, &Path)) -> Ran {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let read =
                    |p: &Path| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned());
                return match (read(out), read(err)) {
                    (Ok(out), Ok(err)) => Ran::Exited {
                        ok: status.success(),
                        code: status.code(),
                        out,
                        err,
                    },
                    (Err(e), _) | (_, Err(e)) => Ran::Broken(format!("reading its output: {e}")),
                };
            }
            Ok(None) if start.elapsed() >= limit => {
                kill_group(&mut child);
                return Ran::TimedOut(start.elapsed());
            }
            Ok(None) if cancel.is_cancelled() => {
                kill_group(&mut child);
                return Ran::Broken(STOPPED.into());
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(e) => return Ran::Broken(e.to_string()),
        }
    }
}
