//! The step protocol (realm @nick/craft, node #453) as `craft review run` drives it: the same
//! `start`, `submit`, `status` and `comment` the commands print, called in this process
//! ([`InProcess`]) rather than through a shell, so the loop and the commands cannot drift apart.

use std::path::{Path, PathBuf};

use anyhow::Result;
use craft_review::cancel::Cancel;
use craft_review::filing;
use craft_step::claude::lock::Held;
use serde_json::Value;

use super::drive::{Driver, Running, is_done};
use super::ending::{Answer, Ending};
pub(crate) use super::lock::Stepped;
use super::lock::{locked, submitting_told};
pub(crate) use super::recovered::Seen;
use super::report::resume_hint;
use super::waits::Watch;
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
    /// The error each task that gave no answer met as its host reported it, as `<task id>=<line>`
    /// (realm @nick/craft, node #639).
    pub(crate) host_errors: Vec<String>,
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
    /// [`Protocol::start`], calling `taken` once the start can no longer be refused on what it was
    /// asked and its long part begins — the gate, of a kind that has one; a kind whose start has no
    /// long part says nothing, its run directory coming at once.
    fn start_watched(&self, cancel: &Cancel, _taken: &dyn Fn()) -> Result<Value> {
        self.start(cancel)
    }
    /// Hands in the step's answers: the next step; a step that failed under the run's lock fails
    /// still holding it ([`super::lock::Failed`]), for its recovery to take over.
    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value>;
    /// [`Protocol::submit`] while `watch` hears what the step waits on and hands a stopping
    /// signal meanwhile on to it: only the review's waits, on the change's mutants
    /// ([`super::waits`]).
    fn submit_watched(&self, run: &Path, said: &Said, _watch: &Watch<'_>) -> Stepped<Value> {
        self.submit(run, said)
    }
    /// How the run in `run` ended after a step whose response was lost, decided as `craft <kind>
    /// recover` decides it, in this process ([`crate::recover`]; realm @nick/craft, nodes #731,
    /// #893), told what the loop `seen`: the ending it prints. Under `held`, the run's lock the
    /// failed step held, so no other process moves the run on between that step and this recovery;
    /// `None`, the recovery takes the lock itself.
    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value>;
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
    /// Whether `e`, a resume the binary refused having taken nothing of the run
    /// ([`super::untaken::Untaken`]), is answered by the run's status as a lost step is — a run
    /// the kind ended already — rather than as the refusal it is.
    fn answered_by_status(_e: &anyhow::Error) -> bool {
        false
    }
    /// The answer to how the loop ended.
    fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer;
    /// The ending of a run whose step's response was lost for `error`, recovered under `held`, the
    /// run's lock the failed step held ([`Protocol::recover`]).
    fn recovered<P: Protocol>(
        d: &Driver<'_, P>,
        run: &Path,
        lost: (&str, Option<Held>),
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

    fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
        super::ending::reviewed(d, ending, r)
    }

    fn recovered<P: Protocol>(
        d: &Driver<'_, P>,
        run: &Path,
        (error, held): (&str, Option<Held>),
        r: &mut Running,
    ) -> Ending {
        super::ending::review_recovered(d, run, (error, held), r)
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
pub(crate) struct InProcess<'a> {
    /// The start's arguments, `--record` set.
    pub(crate) start: StartArgs,
    /// The plugin root the run's telemetry is filed through.
    pub(crate) record_root: PathBuf,
    /// What a resume tells the run before its step, under its lock (realm @nick/craft, node #947).
    pub(crate) told: Option<super::lock::Told<'a>>,
}

impl Protocol for InProcess<'_> {
    type Life = Review;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.start_watched(cancel, &|| {})
    }

    fn start_watched(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        start_step(&self.start, cancel, taken)
    }

    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        let w = &crate::filing_worker::BoundedWriter;
        let told = (said.resume, self.told.as_ref());
        submitting_told(run, told, (Kind::Review, w), || {
            submit_step(&SubmitArgs {
                run: run.to_path_buf(),
                answers: None,
                degraded: said.degraded.clone(),
                limit: said.limit.clone(),
                resume: said.resume,
                abandoned: said.abandoned.clone(),
                died: said.died.clone(),
                host_errors: said.host_errors.clone(),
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

    fn submit_watched(&self, run: &Path, said: &Said, watch: &Watch<'_>) -> Stepped<Value> {
        super::waits::watched(run, watch, || self.submit(run, said))
    }

    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        crate::recover::review_ending(
            &review_told(Some(&self.record_root), run, seen),
            &crate::filing_worker::BoundedWriter,
            held,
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
