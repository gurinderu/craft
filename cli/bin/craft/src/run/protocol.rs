//! The step protocol (realm @nick/craft, node #453) as `craft review run` drives it: the same
//! `start`, `submit`, `status` and `comment` the commands print, called in this process
//! ([`InProcess`]) rather than through a shell, so the loop and the commands cannot drift apart.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use craft_review::cancel::Cancel;
use craft_review::filing;
use craft_step::claude::lock::Held;
use serde_json::Value;

use super::drive::{Driver, Running, is_done};
use super::ending::{Answer, Ending};
use super::report::resume_hint;
use crate::comment::{CommentArgs, comment_step};
use crate::observed::fence;
use crate::steps::{StartArgs, SubmitArgs, start_step, status_step, submit_step};

/// What a submit tells the binary of the step's tasks.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Said {
    pub(crate) degraded: Vec<String>,
    pub(crate) abandoned: Vec<String>,
    /// What each task that gave no answer last wrote.
    pub(crate) died: Vec<String>,
    pub(crate) limit: Option<String>,
    pub(crate) resume: bool,
    /// The task agents dispatched so far, for the run's telemetry.
    pub(crate) agents: u64,
}

/// The binary's side of the loop.
pub(crate) trait Protocol {
    /// The kind's lifecycle around the shared host/step loop: how a run of it ends, is recovered
    /// and is resumed ([`Review`] for the review).
    type Life: Lifecycle;
    /// Opens the run: its first step; a stop asked through `cancel` cuts its gate, sources and
    /// consumers list short, each saying so.
    fn start(&self, cancel: &Cancel) -> Result<Value>;
    /// Hands in the step's answers: the next step.
    fn submit(&self, run: &Path, said: &Said) -> Result<Value>;
    /// Where the run stands.
    fn status(&self, run: &Path) -> Result<Value>;
    /// Publishes a finished run on its PR: its finished step.
    fn comment(&self, run: &Path) -> Result<Value>;
    /// Files the INCOMPLETE record of a run the loop stopped driving, `not_run` saying why: what
    /// did not land; `None` when nothing was filed.
    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>>;
}

/// What a kind of run does around the shared loop that the loop itself does not decide: the
/// step that ends it, how a stop says to resume it, how its ending is answered and how a step
/// whose response was lost is recovered (realm @nick/craft, nodes #453, #616). The review's is
/// [`Review`]; a kind that ends in files the session reads keeps no fallback writer (`stepped`).
pub(crate) trait Lifecycle {
    /// The kind's name in the loop's own lines.
    const NAME: &'static str;
    /// Whether a resume the binary refused is recovered from `status` rather than stopped.
    const RECOVERS_RESUME: bool;
    /// Whether `step` ends the loop.
    fn terminal(step: &Value) -> bool;
    /// How a stop says to resume `run`, `again` this command on it.
    fn hint(run: &str, again: &str) -> String;
    /// The answer to how the loop ended.
    fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer;
    /// The ending of a run whose step's response was lost for `error`.
    fn recovered<P: Protocol>(
        d: &Driver<'_, P>,
        run: &Path,
        error: &str,
        r: &mut Running,
    ) -> Ending;
}

/// The review's lifecycle: a verdict, an INCOMPLETE record filed for a run the loop stopped.
pub(crate) struct Review;

impl Lifecycle for Review {
    const NAME: &'static str = "review";
    const RECOVERS_RESUME: bool = false;

    fn terminal(step: &Value) -> bool {
        is_done(step)
    }

    fn hint(run: &str, again: &str) -> String {
        resume_hint(run, again)
    }

    fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
        super::ending::reviewed(d, ending, r)
    }

    fn recovered<P: Protocol>(
        d: &Driver<'_, P>,
        run: &Path,
        error: &str,
        r: &mut Running,
    ) -> Ending {
        super::ending::review_recovered(d, run, error, r)
    }
}

/// `step` on `run` under the run's lock, as the Claude Code driver's submit holds it
/// ([`crate::observed::submit`]; realm @nick/craft, node #841): a recovery run by hand on the run
/// marks its stop in the state this step saves, so each waits for the other rather than one save
/// drop the other's. Held over the kind's step alone, never over its agents' work; a lock not had
/// within its bound fails the step, as any step's failure.
///
/// # Errors
/// When the run's lock cannot be had, or as `step`.
pub(crate) fn locked<T>(run: &Path, step: impl FnOnce() -> Result<T>) -> Result<T> {
    holding(run, |_| step())
}

/// A submit's `step` on `run` under the run's lock ([`locked`]), refused before it takes anything
/// on a run a recovery marked stopped unless it is a `resume`, as the Claude Code driver's submit
/// is ([`crate::observed::fence`]): the recovery filed the run's stop, so a plain submit going on
/// would file a finished record beside it.
///
/// # Errors
/// When the run's lock cannot be had, [`fence::Refused`] on a marked run, or as `step`.
pub(crate) fn submitting<T>(
    run: &Path,
    resume: bool,
    step: impl FnOnce() -> Result<T>,
) -> Result<T> {
    holding(run, |held| {
        fence::refused(held, run, resume)?;
        step()
    })
}

fn holding<T>(run: &Path, step: impl FnOnce(&Held) -> Result<T>) -> Result<T> {
    let held = craft_step::claude::lock::hold(run)
        .with_context(|| format!("taking the run's lock in {}", run.display()))?;
    #[cfg(test)]
    super::locked_tests::seen(run);
    let stepped = step(&held);
    #[cfg(test)]
    super::locked_tests::seen(run);
    drop(held);
    stepped
}

/// The protocol in this process: the commands' own functions.
pub(crate) struct InProcess {
    /// The start's arguments, `--record` set.
    pub(crate) start: StartArgs,
    /// The plugin root the run's telemetry is filed through.
    pub(crate) record_root: PathBuf,
}

impl Protocol for InProcess {
    type Life = Review;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        start_step(&self.start, cancel)
    }

    fn submit(&self, run: &Path, said: &Said) -> Result<Value> {
        submitting(run, said.resume, || {
            submit_step(&SubmitArgs {
                run: run.to_path_buf(),
                answers: None,
                degraded: said.degraded.clone(),
                limit: said.limit.clone(),
                resume: said.resume,
                abandoned: said.abandoned.clone(),
                died: said.died.clone(),
                observed: None,
                agents: Some(said.agents),
                // Neither host prints what its tasks spent in output tokens alone.
                output_tokens: None,
                output_tokens_scope: None,
                record_root: Some(self.record_root.clone()),
                paging: crate::paged::Paging::default(),
            })
        })
    }

    fn status(&self, run: &Path) -> Result<Value> {
        status_step(run)
    }

    fn comment(&self, run: &Path) -> Result<Value> {
        locked(run, || {
            comment_step(&CommentArgs {
                run: run.to_path_buf(),
                pr: self.start.pr,
                record_root: Some(self.record_root.clone()),
                paging: crate::paged::Paging::default(),
            })
        })
    }

    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        // Its filing saves a note in the run's state when its record does not land.
        let filed = locked(run, || {
            Ok(filing::unfinished(
                run,
                not_run,
                &crate::filing_worker::BoundedWriter,
            ))
        });
        filed.unwrap_or_else(|e| Some(vec![format!("the run record — {e:#}")]))
    }
}
