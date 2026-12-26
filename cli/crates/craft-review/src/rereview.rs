//! A re-review — one of the parts of the engine's review the CLI carries before the engine goes
//! (realm @nick/craft, node #445) — as the review engine's Scout, Adjudicate and
//! Synthesize phases run one (`integrations/shared/review-prior-round.mjs`, `integrations/shared/review-prior-basis.mjs`,
//! `integrations/shared/review-adjudicate-priors.mjs`, `integrations/shared/review-reconcile-priors.mjs`, `integrations/shared/review-ledger.mjs`):
//! a run of a branch builds on its newest earlier round ([`crate::chain`]); its lenses review the
//! fix commits since that round's head, or the whole diff again every `fullEvery`-th round; each
//! finding that round left open is adjudicated again, or carried open as it stands when those
//! commits plainly could not have touched it ([`touched`]); a lens finding repeating a still-live
//! prior is absorbed into it rather than reported twice; a Critical or High prior adjudicated
//! resolved, or lowered in severity, is attacked by a red team before the lenses run; and its
//! ledger carries every live finding, the author's settled ones and the tombstones of resolved ones
//! to the next round.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ledger::LedgerRow;
use crate::prompts::ReScope;

mod absorb;
pub mod branch;
mod carry;
mod carry_check;
mod clear;
mod covered;
mod dropped;
pub mod interrupted;
mod judge;
mod rebased;
mod red_team;
mod reverify;
mod start;
mod touched;
pub mod unchanged;

pub use absorb::absorb;
pub(crate) use absorb::{Tracked, absorb_tracked};
pub use carry::{ledger, resolved_note};
pub(crate) use clear::{clear_unverified, restore_cleared};
pub(crate) use covered::live_repeat;
pub use dropped::{NotCarried, Unread};
pub use judge::{hold_deferrals, judge, tasks};
pub(crate) use rebased::{exit as rebased_exit, said as rebased_said};
pub use red_team::{take as take_attacks, tasks as attack_tasks};
pub(crate) use reverify::{take as reverify, take_unjudged};
pub use start::{Asked, begin, scope};
pub use touched::{first_tasks, second_tasks};
#[cfg(test)]
use {carry::TOMBSTONES_MAX, start::take_ledger};

/// What became of a prior round's finding in this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fate {
    /// Open, its adjudicator not yet answered.
    Pending,
    Resolved,
    StillOpen,
    /// The site changed and now holds a different defect of the same kind.
    Regressed,
    /// Set aside by its author (`rejected`, `justified`): carried until its carry-check answers.
    Carried,
    /// Never checked against the code: carried unverified, nothing to adjudicate.
    Unverified,
    /// Set aside by its author, and the code around it unchanged since: it leaves the ledger as a
    /// `dismissed` tombstone.
    Retired,
    /// Known and deferred: its question still holds (`deferralHeld`) and the code of its file is
    /// unchanged since the question's anchor (realm @nick/craft, node #680), so it is carried,
    /// deferred, out of the verdict.
    Deferred,
    /// Still open, but a remembered record sets it aside this round: it leaves the ledger as the
    /// author's word the memory writes (`Memory::ledger_rows`).
    SetAside,
    /// Covered by a project rule last round, and its file and the lint configuration unchanged
    /// since that round's head: carried with no adjudicator until the recall says whether its rule
    /// still covers it unchanged (`Memory::hold_covered`; realm @nick/craft, node #847).
    Covered,
    /// Reopened, but set aside before any verifier judged it (its tier `skipped`): handed to this
    /// round's verifiers as a finding of its own, which holds the verdict only once confirmed
    /// ([`reverify`]; realm @nick/craft, node #847).
    Reverify,
    /// Never checked against the code (`Route::Skip`), and its originating lens(es) re-read its
    /// file cleanly in this round without re-reporting it: dropped from the next round's ledger
    /// (neither carried open nor written as a fake verified tombstone).
    Cleared,
}

/// One finding of the prior round and its fate here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriorFinding {
    pub row: LedgerRow,
    pub fate: Fate,
    /// Its adjudicator placed it this round, so its line is where the defect sits now; false for
    /// one carried without an adjudicator.
    #[serde(default)]
    pub located: bool,
    /// The record a memory judge says its code goes against (`memoryContradicts`), when one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contradicts: Option<Value>,
    /// Original `Critical`/`High` severity when the adjudicator applied a `residualSeverity`
    /// downgrade, pending independent red-team verification. Cleared once red-team settles it or
    /// gives no valid answer, the row then holding this severity again
    /// ([`Self::revert_downgrade`]); never written into [`LedgerRow`].
    #[serde(
        rename = "downgradedFrom",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub downgraded_from: Option<String>,
}

impl PriorFinding {
    /// Whether it still holds this run's verdict: open or regressed, and checked against the code
    /// — neither carried unverified nor set aside before any verifier judged it.
    #[must_use]
    pub fn gates(&self) -> bool {
        matches!(self.fate, Fate::StillOpen | Fate::Regressed)
            && self.row.tier != "unverified"
            && !reverify::reopened_unverified(self.fate, &self.row.tier)
    }

    /// Takes back the lower severity its adjudicator gave, which no red team verified for `cause`:
    /// the row holds the original one again, its rationale what is still broken and that the
    /// lowering is unverified. Returns the original and the lowered severity; `None`, and nothing
    /// changed, when no downgrade is pending.
    pub(crate) fn revert_downgrade(&mut self, cause: &str) -> Option<(String, String)> {
        let original = self.downgraded_from.take()?;
        self.row.why = crate::absorbed::unverify_lowering(&self.row.why, cause);
        let lowered = std::mem::replace(&mut self.row.severity, original.clone());
        Some((original, lowered))
    }

    /// The prior as a round that ended before its red team settled a pending downgrade leaves and
    /// reports it ([`Self::revert_downgrade`]); any other as it is.
    pub(crate) fn at_stop(&self) -> Self {
        let mut p = self.clone();
        p.revert_downgrade("the round ended before its red team settled it");
        p
    }
}

/// Where carry-checks compare against when building on a prior round.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CarryFrom {
    /// Use the prior round's normal start ([`PriorRun::read_from`]).
    #[default]
    FollowRead,
    /// Use a specific commit: one preserved across an incomplete re-scan, the one an unanswered
    /// carry-check was asked of, or, over a chain carried across a rebase, the head the prior round
    /// really read, which is off `HEAD`'s history.
    Commit(String),
    /// An incomplete prior lacks a single checkable commit covering the unreviewed range (e.g.
    /// lost base, empty `from` and `carry_from`, `NO_MEETING`, or unmergeable `(since, carry_from)`),
    /// or the commit an unanswered carry-check was asked of is off `HEAD`'s history,
    /// so dismissed and covered findings cannot be proven untouched (fail closed).
    Uncheckable,
}

impl CarryFrom {
    /// Whether this is the default [`Self::FollowRead`] variant (omitted in serialized state).
    #[must_use]
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::FollowRead)
    }

    /// Whether the carry-check base is uncheckable and must fail closed.
    #[must_use]
    pub const fn is_uncheckable(&self) -> bool {
        matches!(self, Self::Uncheckable)
    }
}

/// The prior run a re-review builds on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriorRun {
    pub dir: String,
    pub round: u32,
    pub head: String,
    /// A `fresh` delta whose base is this round's head continues its chain ([`crate::chain::locate`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub joined: bool,
    /// That round ended INCOMPLETE and left its link with what it had (realm @nick/craft, node #982).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub incomplete: bool,
    /// Where this run's fix commits are read from when not that round's head: the commit an
    /// incomplete round's lenses read from, so what it never finished is read again; the earlier
    /// head a delta asked for; or, after a rebase, the commit that took that head's place.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub since: String,
    /// The rebase this run carried the chain over: reading starts at the commit that took that
    /// round's head's place, while what stood around a finding is still told by the head itself
    /// (realm @nick/craft, node #1059).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebased: Option<crate::chain::Rebased>,
    /// Where carry-checks compare against: [`CarryFrom::FollowRead`] by default, a commit of its own
    /// ([`CarryFrom::Commit`]), or [`CarryFrom::Uncheckable`] when no checkable base covers
    /// the unreviewed range.
    #[serde(default, skip_serializing_if = "CarryFrom::is_default")]
    pub carry_from: CarryFrom,
    /// What the chain's rounds covered up to that one, as its link says it; `None` when it does
    /// not (realm @nick/craft, node #1054).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covered: Option<crate::chain::Covered>,
    /// The rows of its link are not those it filed: the author dismissed a finding since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
}

impl PriorRun {
    /// The commit this run's fix commits start at.
    #[must_use]
    pub fn read_from(&self) -> &str {
        if self.since.is_empty() {
            &self.head
        } else {
            &self.since
        }
    }

    /// The commit carry-checks compare against: its own when it has one
    /// ([`CarryFrom::Commit`]), [`Self::read_from`] otherwise, or `None` when no checkable base
    /// covers the unreviewed range ([`CarryFrom::Uncheckable`]).
    #[must_use]
    pub fn carry_from(&self) -> Option<&str> {
        match &self.carry_from {
            CarryFrom::Commit(c) if !c.is_empty() => Some(c.as_str()),
            CarryFrom::FollowRead | CarryFrom::Commit(_) => Some(self.read_from()),
            CarryFrom::Uncheckable => None,
        }
    }
}

/// Where a run stands in its branch's chain of rounds, and what it made of the prior round.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Chain {
    /// The repository's shared git directory and the branch: the chain's key.
    pub repo: String,
    pub branch: Option<String>,
    /// Where the branch came from when a pull request named it, on a detached `HEAD`
    /// ([`branch::resolve`]); absent for a checked-out branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch_from: Option<String>,
    /// The pull request under review, which a run asked to comment publishes on: the one given
    /// (`pr`), else the one whose head named the branch on a detached `HEAD`; absent, the
    /// checked-out branch's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<u64>,
    /// That pull request is a release-please release PR, as gh named its head branch: the record
    /// says the review was a release's (realm @nick/craft, node #763). Absent in a state written
    /// before it, and for any other run.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub release: bool,
    /// The line naming craft's own worktree the run reviews the PR given in, its `HEAD` short of
    /// the PR's head ([`branch::checkout`]); absent, the run reviews the checkout it started in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    /// The directory of the change the run reviews (`path`), the chain's key beside them; empty,
    /// the whole change.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scope: String,
    /// This run's round, 1 on a first review.
    pub round: u32,
    /// The branch's own base, which the record names; the run's diff is what its lenses reviewed.
    pub base: String,
    pub prior: Option<PriorRun>,
    /// Why the run builds on no prior round.
    pub unchained: Option<String>,
    /// Why the chain was not carried over a rewrite of the branch ([`crate::chain::rebase`]), or past
    /// a restart marker, which a delta refused for its base says too. Handed on from [`begin`], never
    /// kept in the state.
    #[serde(skip)]
    pub uncarried: Option<String>,
    /// Why a re-review's lenses review the whole diff again rather than the fix commits.
    pub rescan: Option<String>,
    /// The `fullEvery` the period falls on this round with, 0 when it does not. Handed from
    /// [`begin`] to [`scope`], never kept in the state.
    #[serde(skip)]
    pub period: u32,
    /// A whole re-read is owed: an earlier round the period fell on, or this one, had nothing but a
    /// rebase to read ([`Self::still_owes`]). Absent in a state written before it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub owed: bool,
    /// The period is why the whole diff is read again, no other reason first, and `HEAD` has moved
    /// from the prior round's head; uncommitted edits do not move it. Whether that lowers the depth
    /// asked is decided once the scope is known ([`Chain::lowers_depth`], realm @nick/craft, node
    /// #1057). Never kept in the state.
    #[serde(skip)]
    pub periodic: bool,
    /// The periodic re-read lowered the full depth asked to light, which the report and the
    /// record name. Optional, so a state written before it reads as a run that lowered nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lightened: bool,
    /// How the run is asked to read, which its link says of the round it finishes. Absent
    /// in a state written before it, whose link then says nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<crate::chain::Depth>,
    /// The directory of the gate handed to the run (`--gate-from`), whose answer decides whether an
    /// earlier round's verdict may stand. Never kept in the state.
    #[serde(skip)]
    pub gate_from: Option<std::path::PathBuf>,
    /// The digest of the files git says nothing of that the run reads beside ([`crate::git::untracked`]), taken at
    /// its start. Empty when git could not list them, and in a state written before it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub untracked: String,
    /// The memory records the run is given (`priorDecisions`), before any recall, which may merge
    /// the store's own copy over one. `None` when they could not be read, and in a state written
    /// before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub given: Option<crate::chain::cover::Given>,
    /// The prior round nothing changed since: the run hands out no task and gives that round's
    /// verdict, at most Warning ([`unchanged`]; realm @nick/craft, node #1054). Absent in a state
    /// written before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unchanged: Option<unchanged::Unchanged>,
    pub priors: Vec<PriorFinding>,
    /// The prior round's tombstones, carried.
    pub tombstones: Vec<LedgerRow>,
    /// Lens findings absorbed into a still-live prior, and fresh ones that match a tombstone.
    pub absorbed: usize,
    pub regressions: usize,
    /// The ledger the run left for its next round, once it is done.
    pub ledger: Vec<LedgerRow>,
    /// A run a parent engine launched (`--nested`): it files no round record. Optional, so a state
    /// written before it reads as a run of the branch's chain.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nested: bool,
    /// When the run started, in milliseconds since the epoch: the round record's place in its
    /// chain ([`crate::chain::RoundRecord::started_at_ms`]). 0 in a state written before it.
    pub started_at_ms: u64,
    /// The open findings of an earlier round this run names without judging — the branch's newest
    /// round a `fresh` run did not carry, or the newest round a rewrite left off `HEAD`'s history,
    /// found by this run or kept by the INCOMPLETE link it builds on or the restart marker it
    /// starts or joins an older round past — named so the report does not read as though they were judged (realm
    /// @nick/craft, nodes #982, #1059).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_carried: Option<NotCarried>,
    /// Those findings' rows, which only a round that stops INCOMPLETE leaves in its link: its next
    /// round judges them, rather than lose them to a new chain no round finished (realm
    /// @nick/craft, node #982).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<LedgerRow>,
    /// The priors, by their place in `priors`, reopened this round: by their carry-check, the code
    /// around a dismissed one changed, or by a red team that defeated a resolved one's fix. Optional,
    /// so a state written before it reads as a run that reopened none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reopened: Vec<usize>,
    /// The priors, by their place in `priors`, carried still open without an adjudicator: no fix
    /// commit touched them ([`touched`]; realm @nick/craft, node #1067). Optional, so a state
    /// written before it reads as a run that judged them all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub untouched: Vec<usize>,
    /// What the prior round read, as its record filed it, handed from [`begin`] to the run's
    /// shadow ([`crate::read::shadow`]) and never kept in the state.
    #[serde(skip)]
    pub prior_read: Option<crate::read::Read>,
    /// What the lenses of the incomplete prior round finished reading, handed from [`begin`] to
    /// the run's own rounds ([`crate::narrow`]) and never kept here in the state.
    #[serde(skip)]
    pub(crate) prior_lens_reads: Option<crate::narrow::LensReads>,
}

impl Chain {
    /// Whether the period lowers this round to light depth, whatever depth was asked: only when
    /// `fullEvery` is 2 or more, the round really re-reads the whole diff (`re_review`), the prior
    /// round finished, and the period is why with `HEAD` moved from that round's head
    /// ([`Self::periodic`]). Any other round keeps the depth asked (realm @nick/craft, node #1057).
    #[must_use]
    pub fn lowers_depth(&self, re_review: ReScope) -> bool {
        self.periodic
            && self.period >= 2
            && re_review == ReScope::Rescan
            && self.prior.as_ref().is_some_and(|p| !p.incomplete)
    }

    /// Whether the run leaves the whole re-read it was owed to its branch's next round: until a
    /// round that read the whole diff again (`re_review`) has `finished` (realm @nick/craft, node
    /// #1059).
    pub(crate) fn still_owes(&self, re_review: ReScope, finished: bool) -> bool {
        self.owed && !(finished && re_review == ReScope::Rescan)
    }

    /// The priors still holding the verdict, as findings. A Critical/High prior whose adjudicator
    /// downgrade has not yet been verified by red-team (`downgraded_from`) keeps its original
    /// severity so a stopped run never disarms the blocker before red-team settles.
    #[must_use]
    pub fn gating(&self) -> Vec<Value> {
        self.priors
            .iter()
            .filter(|p| p.gates())
            .map(|p| {
                let mut f = p.row.finding();
                if let (Some(orig), Some(o)) = (&p.downgraded_from, f.as_object_mut()) {
                    o.insert("severity".into(), Value::String(orig.clone()));
                }
                f
            })
            .collect()
    }

    /// The priors carried still open without an adjudicator ([`Self::untouched`]), those a record
    /// set aside since left out.
    pub(crate) fn untouched_open(&self) -> impl Iterator<Item = &PriorFinding> {
        self.untouched
            .iter()
            .filter_map(|&i| self.priors.get(i))
            .filter(|p| p.fate == Fate::StillOpen)
    }

    /// The priors still open, regressed or carried unverified that a memory judge marked as going
    /// against a record, as findings carrying the mark.
    #[must_use]
    pub fn contradicting(&self) -> Vec<Value> {
        self.priors
            .iter()
            .filter(|p| matches!(p.fate, Fate::StillOpen | Fate::Regressed | Fate::Unverified))
            .filter_map(|p| {
                let mut f = p.row.finding();
                f.as_object_mut()?
                    .insert("memoryContradicts".into(), p.contradicts.clone()?);
                Some(f)
            })
            .collect()
    }

    /// The priors carried as Known and deferred, as findings their report section lists.
    #[must_use]
    pub fn deferred(&self) -> Vec<Value> {
        self.priors
            .iter()
            .filter(|p| p.fate == Fate::Deferred)
            .map(|p| {
                let mut f = p.row.finding();
                if let Some(o) = f.as_object_mut() {
                    o.insert("priorKind".into(), Value::from("question"));
                }
                f
            })
            .collect()
    }

    /// How many priors met each fate: resolved, still open, regressed, carried, unverified, retired.
    #[must_use]
    pub fn tally(&self) -> [usize; 6] {
        let n = |f: Fate| self.priors.iter().filter(|p| p.fate == f).count();
        [
            n(Fate::Resolved),
            n(Fate::StillOpen) + n(Fate::Pending) + n(Fate::Reverify),
            n(Fate::Regressed),
            n(Fate::Carried) + n(Fate::Deferred) + n(Fate::SetAside) + n(Fate::Covered),
            n(Fate::Unverified),
            n(Fate::Retired),
        ]
    }

    /// How many unverified priors were cleared this round after their originating lens(es) re-read
    /// their file cleanly without re-reporting them.
    #[must_use]
    pub fn cleared(&self) -> usize {
        self.priors
            .iter()
            .filter(|p| p.fate == Fate::Cleared)
            .count()
    }
}

#[cfg(test)]
mod tests;
