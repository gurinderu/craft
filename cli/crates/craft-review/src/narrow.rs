//! What a round after an INCOMPLETE one need not read again (realm @nick/craft, node #1058). The
//! incomplete round's link says of each lens dispatch it finished what that dispatch read, from
//! which commit and through which ([`LensReads`]); the next round, whose range stays the whole one
//! the incomplete round had, starts each of those at the commit it was read through and hands it
//! only its files changed since — no task at all when none did. A lens that never returned, did not
//! finish or was not planned then reads the whole range, and so does every lens whenever it is not
//! certain that nothing goes unread: a lens started too late loses a defect, one started too early
//! costs a read. The doubts of the whole round are settled at its start ([`begin`]), those of one
//! dispatch once the plans are in ([`settle`]), each with its reason, which the report names.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::chain::Depth;
use crate::chain::cover::Given;
use crate::consumers::Consumers;
use crate::plan::Plan;
use crate::prompts::{PromptContext, ReScope};
use crate::rounds::{Dispatch, lens_and_slice};

mod filed;
mod said;
mod start;
#[cfg(test)]
mod tests;

pub(crate) use filed::filed;
pub(crate) use said::lines;
pub(crate) use start::{begin, settle};

/// What one lens dispatch — a lens of a profile, over its whole part or a slice of it — read
/// completely: every file of its part, from one commit through another, in one round or several.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LensRead {
    pub profile: String,
    pub lens: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub slice: String,
    pub files: Vec<String>,
    /// The repository's rule files its plan named: none when no scout answered.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    pub from: String,
    pub through: String,
    /// The round that last read any of it.
    pub round: u32,
}

/// The lens reads an incomplete round's link hands the next round, and what decides whether it may
/// lean on them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LensReads {
    /// The weakest depth any of them was read at.
    pub depth: Depth,
    /// The files git says nothing of they were read beside ([`crate::git::untracked`]), empty when
    /// not known.
    pub untracked: String,
    /// The memory records given to the rounds that read them.
    pub given: Option<Given>,
    /// Why the next round reads everything whole for all these say; empty when nothing does.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub held: String,
    pub reads: Vec<LensRead>,
}

/// Where one lens dispatch of this round starts, later than the round's own range.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    /// The commit an earlier round read its part through.
    pub commit: String,
    /// Where that reading started.
    pub from: String,
    pub round: u32,
    /// Its files changed since, those that left the range among them: all it reads. None left: it is
    /// not sent.
    pub files: Vec<String>,
}

/// What a round makes of the lens reads the incomplete round before it left.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Narrow {
    /// The reads this round may lean on; `None` when the round before finished or something holds
    /// every lens to the whole range.
    #[serde(skip_serializing_if = "Option::is_none")]
    prior: Option<LensReads>,
    /// The incomplete round before.
    round: u32,
    /// Why every lens reads the whole range after an incomplete round.
    #[serde(skip_serializing_if = "String::is_empty")]
    held: String,
    settled: bool,
    /// The dispatches that start later, by their key.
    starts: BTreeMap<String, Start>,
    /// Why each other dispatch reads the whole range.
    whole: BTreeMap<String, String>,
    /// Every path touched since each commit a dispatch starts at.
    touched: BTreeMap<String, Vec<String>>,
}

impl Narrow {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether some lens of this round read less than its range.
    #[must_use]
    pub fn narrowed(&self) -> bool {
        !self.starts.is_empty()
    }

    /// Why every lens reads the whole range though the round before was incomplete.
    pub(crate) fn held(&self) -> Option<&str> {
        Some(self.held.as_str()).filter(|h| !h.is_empty())
    }

    /// Where the dispatch of `key` starts, when later than the round's range.
    pub(crate) fn start(&self, key: &str) -> Option<&Start> {
        self.starts.get(key)
    }

    /// `d` as this round sends it: over its files changed since it was read, or not at all when
    /// none was; as planned when it starts with the range.
    pub(crate) fn cut<'a>(&self, mut d: Dispatch<'a>) -> Option<Dispatch<'a>> {
        let Some(start) = self.start(&d.key()) else {
            return Some(d);
        };
        if start.files.is_empty() {
            return None;
        }
        match &mut d.slice {
            Some((_, slice)) => slice.files.clone_from(&start.files),
            None => d.own.clone_from(&start.files),
        }
        d.start = Some(start.clone());
        Some(d)
    }

    /// `ctx` as a dispatch that starts at `start` is told it: the commits since it, and the
    /// consumers of what they touched.
    pub(crate) fn context<'c>(
        &self,
        ctx: &'c PromptContext,
        start: Option<&Start>,
    ) -> Cow<'c, PromptContext> {
        let Some(start) = start else {
            return Cow::Borrowed(ctx);
        };
        Cow::Owned(PromptContext {
            base: start.commit.clone(),
            across: None,
            re_review: ReScope::Fixes,
            consumers: ctx.consumers.of_files(self.since(&start.commit)),
            ..ctx.clone()
        })
    }

    fn since(&self, commit: &str) -> &[String] {
        self.touched.get(commit).map_or(&[], Vec::as_slice)
    }

    /// The consumers list as this round's lenses were owed it: only what was touched since the
    /// earliest start when every lens of the one profile shown it starts later than the range.
    pub(crate) fn owed<'c>(&self, all: &'c Consumers) -> Cow<'c, Consumers> {
        let shown = |key: &str| lens_and_slice(crate::consumers::PROFILE, key).is_some();
        if !self.narrowed() || self.whole.keys().any(|k| shown(k)) {
            return Cow::Borrowed(all);
        }
        let sent = self.starts.iter();
        let sent = sent.filter(|(k, s)| shown(k) && !s.files.is_empty());
        let files: Vec<String> = sent
            .flat_map(|(_, s)| self.since(&s.commit).iter().cloned())
            .collect();
        Cow::Owned(all.of_files(&files))
    }

    /// The depth of a round that read at `own`, with the lens reads it leaned on: the lenses at the
    /// weaker of the two; the gate, its mutants and the extra lenses ran whole beside them.
    pub(crate) fn depth(&self, own: Depth) -> Depth {
        match self.prior.as_ref().filter(|_| self.narrowed()) {
            Some(before) => own.leaning_on(&before.depth),
            None => own,
        }
    }
}

/// `plan` as a dispatch that starts later is told it: its hot files, those of `files` alone.
pub(crate) fn plan_over<'p>(plan: &'p Plan, files: Option<&[String]>) -> Cow<'p, Plan> {
    let Some(files) = files else {
        return Cow::Borrowed(plan);
    };
    let mut plan = plan.clone();
    plan.churn.retain(|f| files.contains(f));
    Cow::Owned(plan)
}
