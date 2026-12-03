//! The step protocol (realm @nick/craft, node #453) as `craft review run` drives it: the same
//! `start`, `submit`, `status` and `comment` the commands print, called in this process
//! ([`InProcess`]) rather than through a shell, so the loop and the commands cannot drift apart.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::Result;
use craft_review::cancel::Cancel;
use craft_review::filing;
use craft_step::stop::{Driven, resume_of};
use serde_json::Value;

use super::drive::{Driver, Running, is_done};
use super::ending::{Answer, Ending};
use super::host_bin::rehomed;
use super::report::resume_hint;
use super::rerun::unsaid;
use crate::comment::{CommentArgs, comment_step};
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

    fn hint(_run: &str, again: &str) -> String {
        resume_hint(again)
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

/// The protocol in this process: the commands' own functions.
pub(crate) struct InProcess {
    /// The start's arguments, `--record` set.
    pub(crate) start: StartArgs,
    /// The plugin root the run's telemetry is filed through.
    pub(crate) record_root: PathBuf,
    /// `--host-bin` as given, resolved again where the start lays the run's tasks.
    host_bin: Option<PathBuf>,
    /// The command the start told its run when its tasks start elsewhere than craft did.
    moved: OnceLock<Driven>,
    /// Where a run's state that could not be told so is said.
    log: Box<dyn Fn(&str) + Send + Sync>,
}

impl InProcess {
    /// The protocol of a start with `start`, its run filed through `record_root`, the host binary
    /// `host_bin` as given, a run that could not be told its command said to `log`.
    pub(crate) fn new(
        start: StartArgs,
        record_root: PathBuf,
        host_bin: Option<PathBuf>,
        log: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        Self {
            start,
            record_root,
            host_bin,
            moved: OnceLock::new(),
            log: Box::new(log),
        }
    }

    /// The command that resumes the run: the one the start told it, else the one it started with.
    pub(crate) fn driven(&self) -> Option<&Driven> {
        self.moved.get().or(self.start.driven.as_ref())
    }

    /// How a stop says to resume `run`: this command again, as [`InProcess::driven`] names it.
    pub(crate) fn again(&self, run: &str) -> String {
        let command = resume_of("review", Path::new(run), self.driven());
        format!("this command again, `{command}`")
    }

    /// The run the start `step` opened told the command that resolves the host binary where its
    /// tasks start — `--pr` may lay craft's own worktree, where they then start (realm
    /// @nick/craft, nodes #517, #856) — or why it could not be told.
    fn tell(&self, step: &Value) {
        match rehomed(step, self.start.driven.as_ref(), self.host_bin.as_deref()) {
            Ok(Some(driven)) => {
                let _set = self.moved.set(driven);
            }
            Ok(None) => {}
            Err(why) => (self.log)(&unsaid(&why)),
        }
    }
}

impl Protocol for InProcess {
    type Life = Review;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        let step = start_step(&self.start, cancel)?;
        self.tell(&step);
        Ok(step)
    }

    fn submit(&self, run: &Path, said: &Said) -> Result<Value> {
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
    }

    fn status(&self, run: &Path) -> Result<Value> {
        status_step(run)
    }

    fn comment(&self, run: &Path) -> Result<Value> {
        comment_step(&CommentArgs {
            run: run.to_path_buf(),
            pr: self.start.pr,
            record_root: Some(self.record_root.clone()),
            paging: crate::paged::Paging::default(),
        })
    }

    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        filing::unfinished(run, not_run, &crate::filing_worker::BoundedWriter)
    }
}

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
