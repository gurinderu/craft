//! What the rounds of a chain covered, as each finished one files it in its link: how far back they
//! read, how closely, beside what, and the verdict they came to. A run nothing changed before
//! inherits that verdict only when it asks for no more (realm @nick/craft, node #1054).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Depth;
use crate::ledger::LedgerRow;
use crate::memory::Memory;
use crate::prompts::ReScope;
use crate::state::RunState;

/// Memory records given to a run (`priorDecisions`): each one's digest, with the id a reason names
/// it by.
pub type Given = BTreeMap<String, String>;

/// What a chain's rounds covered up to one of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Covered {
    /// The commit they read from.
    pub merge_base: String,
    pub depth: Depth,
    /// One of them had uncommitted changes at its start or its filing, so what those hid of its
    /// commit no round read. An edit made and undone in between is not seen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dirty: bool,
    /// The digest of the files git says nothing of that every one of them read beside
    /// ([`crate::git::untracked`]), empty when one of them read beside others than the round before
    /// it, or its filing found others than its start.
    pub untracked: String,
    /// The trunk's commits whose merge one of them read across, leaving out what it brought.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub brought: Vec<String>,
    /// The memory records every one of them was given, never those it recalled for itself; `None`
    /// when they were not given the same, or one's could not be read.
    pub given: Option<Given>,
    pub verdict: String,
    /// The last of them had nothing for a lens in the commits it read since the one before, so its
    /// verdict is of those alone. Absent, false, in a link written before it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub of_fixes: bool,
    /// The digest of the round's ledger as it filed it, which an edit of a row no longer matches.
    pub ledger: String,
}

impl Covered {
    /// What the finished `run` covered with its ledger and `verdict`: its own range on a first
    /// review or a re-scan; over fix commits, the chain's, at the weakest of its rounds' depths —
    /// or the fixes alone, when the round before did not say what it covered.
    #[must_use]
    pub fn of(run: &RunState, verdict: &str) -> Option<Self> {
        let mut own = Self {
            merge_base: run.diff.merge_base.clone(),
            // The lenses an incomplete round before it finished read at that round's depth (realm
            // @nick/craft, node #1058).
            depth: run.rounds.narrow.depth(Depth::reached(run)?),
            dirty: run.diff.dirty,
            untracked: run.chain.untracked.clone(),
            brought: brought(run),
            given: applied(run),
            verdict: verdict.to_owned(),
            of_fixes: run.exit.is_some() && run.context.re_review.is_delta(run.delta),
            ledger: digest(&run.chain.ledger),
        };
        let Some(prior) = continued(run) else {
            return Some(own);
        };
        match &prior.covered {
            Some(before) => {
                own.merge_base.clone_from(&before.merge_base);
                own.depth = own.depth.weakest(&before.depth);
                own.dirty |= before.dirty;
                own.brought.extend(before.brought.iter().cloned());
                if own.untracked != before.untracked {
                    own.untracked.clear();
                }
                own.given = own.given.filter(|g| before.given.as_ref() == Some(g));
            }
            None => prior.read_from().clone_into(&mut own.merge_base),
        }
        Some(own)
    }

    /// This, less what the finished `run` cannot vouch for: the tree in `cwd`, as the round is
    /// filed, is not the one it started on, so some of its lenses may have read another. Only these
    /// two moments are compared: an edit made and undone in between is not seen.
    #[must_use]
    pub fn as_left(mut self, run: &RunState, cwd: &Path) -> Self {
        let stands = crate::resume::unmoved_in(&run.diff, cwd).is_ok();
        self.dirty |= !stands;
        if crate::git::untracked(cwd).ok().as_ref() != Some(&run.chain.untracked) {
            self.untracked.clear();
        }
        self
    }

    /// What the rounds before the unfinished `run` covered, which the round that reads its commits
    /// again goes on from; `None` for one that read the whole branch or a first delta.
    #[must_use]
    pub fn before(run: &RunState) -> Option<Self> {
        continued(run)?.covered.clone()
    }
}

/// What `run` left out of its range: the trunk's commit a merge in its delta brought, when it read
/// the delta across that merge.
fn brought(run: &RunState) -> Vec<String> {
    let across = run.diff.across.iter().filter(|a| !a.synthetic.is_empty());
    across.map(|a| a.parent.clone()).collect()
}

/// The records the launcher gave a run, from its `memory` before any recall; `None` when its list
/// could not be read. The whole record counts, its author and date among it.
pub(crate) fn given(memory: &Memory) -> Option<Given> {
    let of = |d: &crate::memory::PriorDecision| {
        let label = d.keys().next().unwrap_or_default().to_owned();
        (super::hash(d), label)
    };
    let read = memory.unread.is_none();
    read.then(|| memory.decisions.iter().map(of).collect())
}

/// The records `run` was given for what it read: none for one that ended before its lenses.
fn applied(run: &RunState) -> Option<Given> {
    if run.exit.is_some() {
        return Some(Given::new());
    }
    run.chain.given.clone()
}

/// The round `run` reads on from, when it reads only the commits since it.
fn continued(run: &RunState) -> Option<&crate::rereview::PriorRun> {
    let prior = run.chain.prior.as_ref();
    prior.filter(|_| run.context.re_review == ReScope::Fixes)
}

/// The digest of a round's `ledger`.
#[must_use]
pub fn digest(ledger: &[LedgerRow]) -> String {
    super::hash(&ledger)
}

#[cfg(test)]
mod tests;
