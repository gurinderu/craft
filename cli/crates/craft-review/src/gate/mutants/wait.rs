//! How long the join waits for the worker (realm @nick/craft, node #948): until it ends or its own
//! budget, counted from its launch, is spent — not a fixed time after the lens rounds, which the
//! unmutated baseline of a large crate outlasts —, and never past what one submit may wait when a
//! driver bounds its submits (the Claude Code driver's Bash call). While it waits the join says so
//! in a file, which `craft review run` reads for its progress, and a stop that driver is given
//! reaches the worker through the file the worker watches.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::worker::{RESULT, STOP};
use super::{DIR, Mutants};

/// How long a worker whose launch the state did not keep (one an earlier release wrote) is waited
/// for: the bound the join had then.
const LEGACY: Duration = Duration::from_mins(2);
/// How long past its budget the worker has to stop cargo-mutants itself and write its result: its
/// budget is counted from its own start, a moment after its launch.
const PAST_BUDGET: Duration = Duration::from_secs(15);
/// The most one submit of the Claude Code driver waits: its Bash call has 600 s
/// (integrations/shared/cli-review-steps.mjs); the submit may first wait 45 s for the run's lock,
/// a worker that does not answer then has up to 20 s more to stop, and the submit that joins may
/// go on to file the run's telemetry and post on the PR, which take up to 210 s — about 25 s left.
pub(crate) const STEP: Duration = Duration::from_mins(5);
/// The join's line while it waits.
pub(super) const WAITING: &str = "waiting";

/// What bounds a join's wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum By {
    /// Their own budget, counted from their launch.
    Budget,
    /// The most one submit of the driver may wait.
    Step,
    /// A worker whose launch was not kept: the old fixed bound.
    Legacy,
}

/// How long a join waits, and what bounds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wait {
    pub(crate) at_most: Duration,
    pub(crate) by: By,
    /// Their budget, for the lines that name it; 0 when not kept.
    pub(crate) budget_secs: u64,
}

impl Wait {
    /// The wait of a join of `m` at `now_ms` (milliseconds since the epoch), at most `step` when
    /// the driver bounds its submits.
    pub(crate) fn of(m: &Mutants, now_ms: u64, step: Option<Duration>) -> Self {
        let own = if m.launched_ms == 0 || m.budget_secs == 0 {
            Self {
                at_most: LEGACY,
                by: By::Legacy,
                budget_secs: m.budget_secs,
            }
        } else {
            let end = m
                .launched_ms
                .saturating_add(m.budget_secs.saturating_mul(1000))
                .saturating_add(millis(PAST_BUDGET));
            Self {
                at_most: Duration::from_millis(end.saturating_sub(now_ms)),
                by: By::Budget,
                budget_secs: m.budget_secs,
            }
        };
        match step {
            Some(s) if s < own.at_most => Self {
                at_most: s,
                by: By::Step,
                ..own
            },
            _ => own,
        }
    }

    /// The line the join says while it waits.
    pub(super) fn said(&self) -> String {
        let secs = self.at_most.as_secs();
        let until = match self.by {
            By::Budget => format!(
                "until they end or their budget of {}s, counted from their launch, is spent",
                self.budget_secs
            ),
            By::Step => "the most one submit waits".into(),
            By::Legacy => "the bound of a run started by an earlier craft".into(),
        };
        format!("waiting on the change's mutants: up to {secs}s more, {until}")
    }

    /// Why the join stopped a worker that did not end within this wait.
    pub(super) fn stopped(&self) -> String {
        let secs = self.at_most.as_secs();
        match self.by {
            By::Budget => format!(
                "stopped at the join once their budget of {}s ran out, the worker not having stopped them itself",
                self.budget_secs
            ),
            By::Step => format!(
                "stopped at the join after it waited {secs}s, the most one submit of the Claude Code driver waits inside its Bash call (`craft review run` waits up to their whole budget)"
            ),
            By::Legacy => format!("stopped at the join after it waited {secs}s"),
        }
    }
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// Milliseconds since the epoch: a launch kept in the run's state is read by a later process.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, millis)
}

/// What the join of the run in `run` says while it waits for the change's mutants; `None` when it
/// does not wait on them.
#[must_use]
pub fn waiting(run: &Path) -> Option<String> {
    std::fs::read_to_string(run.join(DIR).join(WAITING))
        .ok()
        .filter(|l| !l.trim().is_empty())
}

/// Asks the worker the join of the run in `run` waits on to stop, `why` the line the report then
/// says of it: only while the join waits and the worker has not answered. Whether it was asked.
#[must_use]
pub fn stop_waiting(run: &Path, why: &str) -> bool {
    let dir = run.join(DIR);
    if !dir.join(WAITING).is_file() || dir.join(RESULT).exists() {
        return false;
    }
    std::fs::write(dir.join(STOP), why).is_ok()
}
