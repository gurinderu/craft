//! What the review knows beyond the diff: the project's memory, as the review engine recalls and
//! applies it (realm @nick/craft, nodes #203, #218, #250). One read-only agent recalls, beside the
//! scouts, the active decisions, questions and project rules for the change's paths
//! ([`recall`]); the records the launcher passes (`priorDecisions`: rejections read from a PR's
//! threads, say) add to it ([`merge`]); once the findings are verified, a finding the project
//! already rejected or deferred is set aside under its own section, never dropped ([`apply`]), its
//! record's scope checked against the repository by git here, with no agent, and a near miss
//! decided by the match judge ([`judge`]); then a finding a project rule covers is set aside under
//! its own, decided by the rule judge ([`rules`]). The report names where the records came from and
//! what was not applied; the ledger carries what was set aside as the author's word, so the next
//! round carries it.

mod against;
mod anchor;
mod apply;
mod asked;
mod before;
mod bounds;
mod deferral;
mod degraded;
#[cfg(test)]
mod high_tests;
mod history;
mod id;
mod judge;
mod matching;
mod merge;
mod open;
mod oppose;
#[cfg(test)]
mod parity;
pub mod pin;
#[cfg(test)]
mod pinned_tests;
#[cfg(test)]
mod plain_tests;
mod priors;
mod recall;
mod record;
mod rules;
mod slot;
mod source;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use anchor::Pull;
pub(crate) use anchor::calendar_date as calendar_day;
pub use apply::{Applied, Scope};
pub use asked::{Asked, MatchAsked};
pub(crate) use before::SKIPPED;
pub use history::History;
pub use matching::SURE_WINDOW;
pub use open::{Ask, RecallCut, git_scope};
pub use record::{PriorDecision, RecordKind, validate_prior_decisions};
pub use rules::Covered;
pub(crate) use slot::shows;
pub use slot::{Slot, SlotRecord, lens_block, lens_shown, requiring_set_aside};
pub use source::MemorySource;

pub(crate) use deferral::unchanged_deferrals;
pub(crate) use id::{memory_record_id, split_scope_line};
pub use judge::contradiction_of;
pub(crate) use judge::contradiction_record;
pub(crate) use record::scope_parts;

use crate::content::ContentError;
use crate::ledger::LedgerRow;
use crate::rereview::Chain;
use crate::state::{Task, TaskKind, TaskState};

/// A run's memory: the records it applies, what of them was refused, where they came from, and the
/// findings they set aside.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Memory {
    /// The launcher's own list as it was passed, kept until the recall merges it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passed: Option<Value>,
    /// The launcher asked for no recall of the run's own (`--no-recall`): the list it passed, if
    /// any, is the whole recall, unless it says that one was degraded. Absent in a state written
    /// before it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_recall: bool,
    pub decisions: Vec<PriorDecision>,
    pub refused: Vec<String>,
    pub source: MemorySource,
    pub set_aside: Vec<Value>,
    /// The project rules' warnings: a Critical finding raised under a rule, a finding left in the
    /// verdict for want of the rule judge's verdict.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rule_notices: Vec<String>,
    /// Why the launcher's list could not be read at all, when it could not: refused, the run goes on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
    /// What its judges were asked when their tasks were handed out, read back with their answers.
    #[serde(skip_serializing_if = "Asked::is_empty")]
    pub asked: Asked,
    /// What the lenses set aside on a record's word, taken from their answers and not yet judged
    /// before verification (realm @nick/craft, node #874).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lens_aside: Vec<Value>,
    /// The records a lens's set-aside rested on for an intent their history cannot show: a
    /// question for the owner each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub owner_questions: Vec<String>,
    /// Every id of a record the recall named out of force — withdrawn or superseded (its
    /// `inactive`), or left out as stale —, which the shadow of narrowing keeps a read for
    /// (realm @nick/craft, node #89).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub out_of_force: Vec<String>,
}

impl Memory {
    /// The memory of a run before its recall: the launcher's `passed` list read on its own; a list
    /// that could not be read (`Err`) applies nothing and is named.
    #[must_use]
    pub fn open(passed: Option<Result<Value, String>>) -> Self {
        let (passed, unread) = match passed {
            Some(Ok(v)) => (Some(v), None),
            Some(Err(why)) => (
                None,
                Some(format!(
                    "priorDecisions could not be read ({why}) — no decision applied"
                )),
            ),
            None => (None, None),
        };
        let m = merge::launch(passed.as_ref());
        let mut out = Self {
            passed,
            no_recall: false,
            decisions: m.decisions,
            refused: Vec::new(),
            source: m.source,
            set_aside: Vec::new(),
            rule_notices: Vec::new(),
            unread,
            asked: Asked::default(),
            lens_aside: Vec::new(),
            owner_questions: Vec::new(),
            out_of_force: Vec::new(),
        };
        out.set_refused(m.refused);
        out
    }

    /// Every key of a record the launcher passed (`priorDecisions`): its id and the store's own
    /// ids, which tell a passed record from a recalled one in the run's merged list.
    #[must_use]
    pub fn passed_keys(&self) -> std::collections::BTreeSet<String> {
        let parsed = record::parse(self.passed.as_ref(), &[], &record::plain_label);
        parsed
            .decisions
            .iter()
            .flat_map(|d| d.keys().chain(std::iter::once(d.id.as_str())))
            .map(str::to_owned)
            .collect()
    }

    /// The refusals, the unreadable launcher list named first.
    fn set_refused(&mut self, refused: Vec<String>) {
        self.refused = self.unread.iter().cloned().chain(refused).collect();
    }

    /// The memory of a run that recalls, or that recalls nothing itself: its launcher's records
    /// alone, said so, with why the launcher's recall may not have read the whole store when it
    /// said (`degraded`, `--recall-degraded`, taken only without a recall of the run's own).
    #[must_use]
    pub fn recalling(mut self, recall: bool, degraded: Option<&str>) -> Self {
        if recall {
            return self;
        }
        self.no_recall = true;
        self.source.why =
            "not recalled — the launcher asked for none (--no-recall): only its own records apply"
                .into();
        if let Some(d) = degraded.and_then(degraded::bounded) {
            self.source.why = format!(
                "{}; the launcher's recall may not have read the whole store: {d}",
                self.source.why
            );
            self.source.recall_degraded = Some(d);
        }
        self
    }

    /// The recall agent's task over the change's `paths`, naming the backend `repo` pins.
    ///
    /// # Errors
    /// When its prompt or schema is missing.
    pub fn recall_task(repo: &str, paths: &[String], base: &str) -> Result<Task, ContentError> {
        let pin = pin::pinned_in(std::path::Path::new(repo));
        let (mut ask, RecallCut { cut, grouped }) = Self::recall_ask(paths, base, pin.as_ref())?;
        ask.prompt = format!("{}{}", crate::prompts::repo_directive(repo), ask.prompt);
        Ok(ask.task(TaskKind::Recall { cut, grouped }))
    }

    /// The paths a round reviews, for the memory's bounds to rank by: the changed files of its
    /// diff (a re-review's delta) and those of the prior findings it re-adjudicates.
    #[must_use]
    pub fn focus(files: &[String], chain: &Chain) -> Vec<String> {
        let mut out = files.to_vec();
        for p in &chain.priors {
            let f = p.row.finding();
            if let Some(file) = f.get("file").and_then(Value::as_str)
                && !out.iter().any(|x| x == file)
            {
                out.push(file.to_owned());
            }
        }
        out
    }

    /// Reads the recall's answer among `tasks`, if one was asked for, and merges the launcher's
    /// records into it, the cap keeping those closest to the reviewed `paths`. A recall that gave
    /// no answer applies the launcher's records alone.
    pub(crate) fn take_recall(&mut self, tasks: &[Task], paths: &[String]) {
        let Some((task, cut, grouped)) = tasks.iter().find_map(|t| {
            if let TaskKind::Recall { cut, grouped } = t.kind {
                Some((t, cut, grouped))
            } else {
                None
            }
        }) else {
            return;
        };
        let answer = task
            .answer
            .as_ref()
            .filter(|_| task.state == TaskState::Answered);
        self.take_recalled(answer, RecallCut { cut, grouped }, paths);
    }

    /// The ledger rows of the findings set aside: the author's word, which the next round carries.
    /// One a project rule covered is `covered`, not a dismissal: the next round adjudicates it like
    /// an open prior and applies the rules afresh (`priorDisposition`).
    #[must_use]
    pub fn ledger_rows(&self) -> Vec<LedgerRow> {
        self.set_aside
            .iter()
            .map(|f| {
                let disposition = match f.get("priorKind").and_then(Value::as_str) {
                    Some("question") => "deferred",
                    Some("rule") => "covered",
                    _ => "rejected",
                };
                LedgerRow {
                    disposition: disposition.into(),
                    tier: f
                        .get("priorTier")
                        .and_then(Value::as_str)
                        .unwrap_or("confirmed")
                        .into(),
                    ..LedgerRow::open(f)
                }
            })
            .collect()
    }

    /// The report's sections: what was set aside this round and the `carried` deferred priors, what
    /// the rules covered, which of the verdict's `findings` go against a record, where the records
    /// came from, what was refused.
    #[must_use]
    pub fn report(&self, carried: &[Value], findings: &[Value]) -> String {
        self.report_noting(carried, findings, &[])
    }

    /// [`Memory::report`] with the `applied` notes — what the decisions and the rules did — listed
    /// under the memory line, each plain ([`crate::plain::plain`]): built from the data, so no
    /// rendered text is searched for where they go.
    #[must_use]
    pub fn report_noting(&self, carried: &[Value], findings: &[Value], applied: &[&str]) -> String {
        // What a lens set aside is listed under its own section (realm @nick/craft, node #874).
        let (lens, own): (Vec<Value>, Vec<Value>) = self
            .set_aside
            .iter()
            .cloned()
            .partition(before::is_lens_aside);
        let listed: Vec<Value> = own.iter().chain(carried).cloned().collect();
        let applied: String = applied
            .iter()
            .map(|n| format!("- {}\n", crate::plain::plain(n)))
            .collect();
        format!(
            "{}{}{}{}{}\n\n## Memory\n- {}\n{applied}{}",
            apply::section(&listed),
            rules::section(&own, &self.rule_notices),
            before::section(&lens),
            judge::contradiction_section(findings),
            before::owner_section(&self.owner_questions),
            crate::plain::plain(&self.source.line()),
            apply::refused_section(&self.refused)
        )
    }
}
