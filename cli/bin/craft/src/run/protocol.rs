//! The step protocol (realm @nick/craft, node #453) as `craft review run` drives it: the same
//! `start`, `submit`, `status` and `comment` the commands print, called in this process
//! ([`InProcess`]) rather than through a shell, so the loop and the commands cannot drift apart.

use std::path::{Path, PathBuf};

use anyhow::Result;
use craft_review::cancel::Cancel;
use craft_review::filing;
use serde_json::Value;

use super::drive::{Driver, Running, is_done};
use super::ending::{Answer, Ending};
use super::lock::{locked, submitting};
pub(crate) use super::recovered::Seen;
use super::report::resume_hint;
use crate::comment::{CommentArgs, comment_step};
use crate::recover::ReviewRecoverArgs;
use crate::steps::{StartArgs, SubmitArgs, start_step, submit_step};
use crate::unfinished::Kind;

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
    /// How the run in `run` ended after a step whose response was lost, decided as `craft <kind>
    /// recover` decides it, in this process ([`crate::recover`]; realm @nick/craft, node #731),
    /// told what the loop `seen`: the ending it prints.
    fn recover(&self, run: &Path, seen: &Seen<'_>) -> Result<Value>;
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
    /// Whether `step` ends the loop.
    fn terminal(step: &Value) -> bool;
    /// How a stop says to resume `run`, `again` this command on it.
    fn hint(run: &str, again: &str) -> String;
    /// Whether `e`, a resume's failure, is the binary's refusal of it outright — nothing of the
    /// run taken —, rather than a step whose response was lost.
    fn declines(e: &anyhow::Error) -> bool;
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

    fn terminal(step: &Value) -> bool {
        is_done(step)
    }

    fn hint(_run: &str, again: &str) -> String {
        resume_hint(again)
    }

    /// A checkout moved or changed since the run started, or a state of another format.
    fn declines(e: &anyhow::Error) -> bool {
        use craft_review::step::StepError;
        e.downcast_ref::<crate::steps::Refused>().is_some_and(|r| {
            matches!(
                r.error,
                craft_review::Error::Step(StepError::Moved { .. } | StepError::Changed(_))
            ) || crate::steps::is_state_version_refusal(&r.error)
        })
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

/// What the review's recovery of the run in `run` is told by this loop, which `seen` it: the full
/// status read, never the brief one a driver that cannot copy the full one asks for, so a run the
/// binary ended ends on its finished step; a re-filed record stamped with `record_root`.
pub(crate) fn review_told(
    record_root: Option<&Path>,
    run: &Path,
    seen: &Seen<'_>,
) -> ReviewRecoverArgs {
    ReviewRecoverArgs {
        lost: seen.told(run),
        agents: Some(seen.agents),
        output_tokens_scope: None,
        brief: false,
        paging: crate::paged::Paging::default(),
        record_root: record_root.map(Path::to_path_buf),
    }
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
        let w = &crate::filing_worker::BoundedWriter;
        submitting(run, said.resume, (Kind::Review, w), || {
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

    fn recover(&self, run: &Path, seen: &Seen<'_>) -> Result<Value> {
        crate::recover::review_ending(
            &review_told(Some(&self.record_root), run, seen),
            &crate::filing_worker::BoundedWriter,
        )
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
