//! The triage run as the binary drives it (realm @nick/craft, node #616): from its arguments and
//! the answers its agents gave so far, the phases `triage-findings.js` runs, in its order — the
//! gatherers, the recall, the memory's judges, the validators, the plan — each asking its agents
//! when its answers are not in, and once all are, the finished run: its plan and its record. The
//! run keeps no derived state: every step derives it again from the answers ([`Answers`]), so a
//! replay of the same answers, a parity case's say, gives the same run.

mod finish;
mod gather;
mod plan;
mod sift;
mod validate;

#[cfg(test)]
#[path = "run/threads_tests.rs"]
mod threads_tests;

use craft_review::memory::{PriorDecision, Scope};
use craft_step::Model;
use craft_store::js::Js;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::TriageError;
use crate::kind::TriageKind;

pub use finish::Finished;

/// What a triage is run with, as `triage-findings.js` reads its arguments.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Args {
    /// The report file to gather from; '' when none.
    pub report: String,
    /// The PR number to gather from; '' when none.
    pub pr: String,
    /// The ref the findings were generated against; '' validates the checked-out tree.
    pub base: String,
    /// The commit the PR forks from, as given (`effectivePrBase` reads it).
    pub pr_base: String,
    /// The repository the findings are in, when it is not the session's own.
    pub repo: String,
    /// The prior ledger's rows, as given.
    pub prior_ledger: Vec<Value>,
    /// The launcher's records (`priorDecisions`), or why they could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prior_decisions: Option<Result<Value, String>>,
    /// Apply only the launcher's records, without a recall of the run's own (`--no-recall`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_recall: bool,
    /// Why the launcher's recall may not have read the whole store (`--recall-degraded`);
    /// meaningful only with `no_recall`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recall_degraded: Option<String>,
    /// The memory backend the repository pinned when the run started, which the recall's prompt
    /// names (realm @nick/craft, node #923); none, no explicit setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_pin: Option<craft_review::memory::pin::Pinned>,
    /// Whether `memory_pin` was read when the run started; a run saved before reads it when loaded.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub memory_pin_read: bool,
    /// The craft release that runs it, for its record.
    pub craft_version: String,
    /// Where the binary files its record (`start --record`); none, and nothing is filed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<Recording>,
    /// The native host at start; old and step-command runs keep `claude-code` (#513).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
    /// The command that drives it when the binary does (`craft triage run`), which its resume line
    /// names; none, the step protocol's own (realm @nick/craft, node #856).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub driven: Option<craft_step::stop::Driven>,
    /// The craft plugin root its tasks last ran in when the binary drives it, which a resume runs
    /// them in unless named another — not the root its record is filed through (realm
    /// @nick/craft, node #855); none, a run the step protocol drives.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft_root: Option<String>,
}

/// What the binary files the run's record with: the craft plugin root its `craftCommit` is read
/// off ("" none), the host session it names ("" none) and the run's identity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Recording {
    pub root: String,
    pub session: String,
    /// The run's identity, kept from its start: what its record files under, so a filing of it
    /// again finds the record already filed (`craft_store::identity`); "" in a run started before
    /// runs kept one, which its resolved directory names instead. That name finds only a record a
    /// binary keeping identities filed under it, never one an older binary filed with no
    /// `filingId`: such a run, refiled past its proof's hour, can file a second record (accepted,
    /// realm @nick/craft, node #843).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
}

/// Where a run stands: the phase whose agents it waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Gather,
    Recall,
    Match,
    Rules,
    Validate,
    Plan,
    Done,
}

/// What the run asks one agent.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub kind: TriageKind,
    pub id: String,
    pub label: String,
    pub prompt: String,
    pub schema: Value,
    pub model: Model,
}

/// The answers the run's agents gave: `None` when the agent was not asked yet, `Some(None)` when
/// it was and gave none.
pub trait Answers {
    fn answer(&self, kind: &TriageKind) -> Option<Option<Js>>;

    /// The answer of the agent of `kind` asked `prompt`; one asked another prompt was not asked
    /// this ([`TriageKind::read_by_prompt`]).
    fn answer_to(&self, kind: &TriageKind, _prompt: &str) -> Option<Option<Js>> {
        self.answer(kind)
    }
}

/// What the run does next: ask the agents of a phase, or end.
#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    Asks(Phase, Vec<Ask>),
    Done(Box<Finished>),
}

/// A phase's outcome: what it found, or the agents to ask first.
pub(crate) enum Ready<T> {
    Got(T),
    Ask(Phase, Vec<Ask>),
}

/// The value of a phase that is ready, else its asks returned from the run.
macro_rules! ready {
    ($e:expr) => {
        match $e {
            Ready::Got(v) => v,
            Ready::Ask(phase, asks) => return Ok(Progress::Asks(phase, asks)),
        }
    };
}

/// The run with `args` as far as `answers` carry it, `scope` observing the scopes of the records
/// the memory checks.
///
/// # Errors
/// When a prompt or schema cannot be rendered.
pub fn run(
    args: &Args,
    answers: &dyn Answers,
    scope: &dyn Fn(&[&PriorDecision]) -> Scope,
) -> Result<Progress, TriageError> {
    let gathered = ready!(gather::gather(args, answers)?);
    let sifted = ready!(sift::sift(args, answers, &gathered, scope)?);
    let validated = ready!(validate::validate(args, answers, &sifted)?);
    let plan = ready!(plan::plan(args, answers, &gathered, &sifted, &validated)?);
    Ok(Progress::Done(Box::new(finish::finish(
        args,
        &gathered,
        &sifted,
        &validated,
        plan.as_ref(),
    ))))
}

/// An agent's ask on the cheap model.
pub(crate) fn sonnet(
    kind: TriageKind,
    id: &str,
    label: &str,
    prompt: String,
    schema: Value,
) -> Ask {
    Ask {
        kind,
        id: id.into(),
        label: label.into(),
        prompt,
        schema,
        model: Model::Sonnet,
    }
}
