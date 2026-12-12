//! A native driver's steps that save the run's state, held under the run's lock (realm
//! @nick/craft, node #841).

use std::path::Path;

use anyhow::Result;
use craft_review::filing::Writer;
use craft_step::claude::lock::Held;
use craft_step::handoff::HandoffError;

use super::refiled::{Refusal, refiled};
use crate::observed::fence;
use crate::unfinished::Kind;

/// `step` on `run` under the run's lock, as the Claude Code driver's submit holds it
/// ([`crate::observed::submit`]; realm @nick/craft, node #841): a recovery run by hand on the run
/// marks its stop in the state this step saves, so each waits for the other rather than one save
/// drop the other's. Held over the kind's step alone, never over its agents' work; a lock not had
/// within its bound fails the step with [`Busy`].
///
/// # Errors
/// When the run's lock cannot be had, or as `step`.
pub(crate) fn locked<T>(run: &Path, step: impl FnOnce() -> Result<T>) -> Result<T> {
    holding(run, |_| step()).map_err(|f| f.error)
}

/// A step that failed: why, and the hold of the run's lock it failed under — `None` when the lock
/// was not had —, which the recovery of the step takes over, so no other process moves the run on
/// between the failed step and its recovery (realm @nick/craft, node #893). Dropped, it lets the
/// lock go.
#[derive(Debug)]
pub(crate) struct Failed {
    pub(crate) error: anyhow::Error,
    pub(crate) held: Option<Held>,
}

impl From<anyhow::Error> for Failed {
    /// A failure under no hold of the run's lock.
    fn from(error: anyhow::Error) -> Self {
        Self { error, held: None }
    }
}

impl std::fmt::Display for Failed {
    /// Said as its error is.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.error, f)
    }
}

/// A step's outcome: what it gave, or [`Failed`].
pub(crate) type Stepped<T> = std::result::Result<T, Failed>;

/// A submit's `step` on `run` under the run's lock ([`locked`]) — a step that fails still holding
/// it ([`Failed`]), for its recovery to take over —, refused before it takes anything
/// on a run a recovery marked stopped unless it is a `resume`, as the Claude Code driver's submit
/// is ([`crate::observed::fence`]): the recovery filed the run's stop, so a plain submit going on
/// would file a finished record beside it. A refused submit files that stop again as the `kind`'s
/// own, through `w`, under the same hold ([`super::refiled`]): in case the recovery's own filing
/// did not land, and with no window for a resume to move the run on between the two.
///
/// # Errors
/// When the run's lock cannot be had, [`Refusal`] on a marked run, or as `step`: a [`Failed`]
/// still holding the lock when it was had.
pub(crate) fn submitting<T>(
    run: &Path,
    resume: bool,
    refile: (Kind, &dyn Writer),
    step: impl FnOnce() -> Result<T>,
) -> Stepped<T> {
    submitting_told(run, (resume, None), refile, step)
}

/// What a resume tells the run in its directory before its step: which command drives it now
/// ([`submitting_told`]).
pub(crate) type Told<'a> = Box<dyn Fn(&Path) + Send + Sync + 'a>;

/// [`submitting`], a `resume` first `told` which command drives the run now — saved in its state
/// —, under the run's lock and only once it is had, before the step and before what the step takes
/// is measured ([`super::untaken`]): a resume another process held the run from leaves the resume
/// line that process relies on as it was (realm @nick/craft, node #947). The review's: its record
/// names a stop by its segment, which telling does not move; a triage's or an audit's names a stop
/// by its state, so their steps keep what a resume is told in the save that commits them
/// (`craft_step::stop::Told`).
///
/// # Errors
/// As [`submitting`].
pub(crate) fn submitting_told<T>(
    run: &Path,
    (resume, told): (bool, Option<&Told<'_>>),
    (kind, w): (Kind, &dyn Writer),
    step: impl FnOnce() -> Result<T>,
) -> Stepped<T> {
    holding(run, |held| {
        if let Err(refused) = fence::refused(held, run, resume) {
            let filed = refiled(held, kind, run, w);
            return Err(Refusal { refused, filed }.into());
        }
        // The step's one snapshot of the notes and observations set aside: one landing later waits
        // for the next step.
        craft_step::noted::snapshot(run);
        if !resume {
            return step();
        }
        if let Some(told) = told {
            told(run);
        }
        // A resume that fails having taken nothing is told apart from one whose step went on.
        super::untaken::resumed(run, step)
    })
}

/// The run's lock another process held past the wait: the step never ran, so nothing of the run
/// was taken, filed or marked — it is that process's, and the run is to be tried again once it
/// lets go, never recovered as a step whose response was lost.
#[derive(Debug)]
pub(crate) struct Busy {
    run: std::path::PathBuf,
    source: HandoffError,
}

/// The exit of a step another process held the run from: `EX_TEMPFAIL`, a temporary failure to
/// try again, apart from every other failure (1) and a refused argument (2).
pub(crate) const BUSY_EXIT: u8 = 75;

/// The line a step command prints on stdout when another process held the run's lock past the
/// wait (`e` a [`Busy`]), for its Claude Code driver to answer as busy rather than recover a lost
/// step (integrations/shared/cli-step-busy.mjs, held to it by `content/parity/busy-refusal.json`):
/// `{"busy":{"run","why"}}`, `why` plain on one line; `None` for any other error.
pub(crate) fn busy_printed(e: &anyhow::Error) -> Option<serde_json::Value> {
    let busy = e.downcast_ref::<Busy>()?;
    Some(serde_json::json!({"busy": {
        "run": busy.run.display().to_string(),
        "why": craft_review::plain::escaped_line(&format!("{e:#}")),
    }}))
}

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "taking the run's lock in {}", self.run.display())
    }
}

impl std::error::Error for Busy {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

#[cfg(test)]
thread_local! {
    /// A shorter wait for the steps this test thread runs ([`Waiting`]).
    static WAIT: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
}

/// How long a step waits for another holder of the run's lock: the lock's own bound, which a test
/// on this thread may shorten ([`Waiting`]).
pub(crate) fn wait() -> std::time::Duration {
    #[cfg(test)]
    if let Some(w) = WAIT.with(std::cell::Cell::get) {
        return w;
    }
    craft_step::claude::lock::TIMEOUT
}

/// The steps this test thread runs wait at most its wait for another holder, until it is dropped.
#[cfg(test)]
pub(crate) struct Waiting;

#[cfg(test)]
impl Waiting {
    pub(crate) fn at_most(wait: std::time::Duration) -> Self {
        WAIT.with(|w| w.set(Some(wait)));
        Self
    }
}

#[cfg(test)]
impl Drop for Waiting {
    fn drop(&mut self) {
        WAIT.with(|w| w.set(None));
    }
}

/// Why the run's lock in `run` was not had: [`Busy`] when another held it past the wait, else the
/// lock's own failure.
pub(crate) fn not_held(run: &Path, e: HandoffError) -> anyhow::Error {
    if matches!(e, HandoffError::Busy { .. }) {
        return Busy {
            run: run.to_owned(),
            source: e,
        }
        .into();
    }
    anyhow::Error::new(e).context(format!("taking the run's lock in {}", run.display()))
}

/// `step` on `run` under the run's lock: let go once it gave its value; still held by the
/// [`Failed`] it failed with, for its recovery to take over.
fn holding<T>(run: &Path, step: impl FnOnce(&Held) -> Result<T>) -> Stepped<T> {
    let held = craft_step::claude::lock::hold_within(run, wait()).map_err(|e| not_held(run, e))?;
    #[cfg(test)]
    super::locked_tests::seen(run);
    let stepped = step(&held);
    #[cfg(test)]
    super::locked_tests::seen(run);
    stepped.map_err(|error| Failed {
        error,
        held: Some(held),
    })
}

#[cfg(test)]
#[path = "told_tests.rs"]
mod told_tests;
