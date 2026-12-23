//! Where the lenses of a round after an incomplete one start: what holds all of them to the whole
//! range, known at the run's start, and what holds one dispatch, known once the plans are in.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{LensRead, LensReads, Narrow, Start};
use crate::git::{self, Diff};
use crate::profile::Profile;
use crate::rereview::Chain;
use crate::rereview::unchanged::other_records;
use crate::rounds::{Dispatch, planned};
use crate::state::RunState;

/// What the run about to read `diff` makes of the lens reads its prior round's link left in
/// `chain`: nothing when that round finished.
pub(crate) fn begin(chain: &mut Chain, diff: &Diff) -> Narrow {
    let reads = chain.prior_lens_reads.take();
    let Some(prior) = chain.prior.as_ref().filter(|p| p.incomplete) else {
        return Narrow::default();
    };
    let n = prior.round;
    let held = reads.as_ref().map_or_else(
        || {
            Some(format!(
                "round {n} was stopped, or its link does not say what each lens read"
            ))
        },
        |r| hold(chain, r, diff, prior.joined),
    );
    Narrow {
        prior: reads.filter(|_| held.is_none()),
        round: n,
        held: held.unwrap_or_default(),
        ..Narrow::default()
    }
}

/// Why no lens may start later than the range, for all `reads` say; `None` when nothing holds them.
fn hold(chain: &Chain, reads: &LensReads, diff: &Diff, joined: bool) -> Option<String> {
    let asked = chain.depth.clone().unwrap_or_default().of_lenses();
    let across = diff
        .across
        .as_ref()
        .is_some_and(|a| !a.synthetic.is_empty());
    let said = |on: bool, why: &str| on.then(|| why.to_owned());
    said(joined, "`fresh` was asked")
        .or_else(|| {
            (chain.period > 0).then(|| {
                format!(
                    "a re-read of everything is due (fullEvery={})",
                    chain.period
                )
            })
        })
        .or_else(|| said(chain.release, "a release is reviewed whole"))
        .or_else(|| said(across, "this delta is read across a merge of the trunk"))
        .or_else(|| Some(reads.held.clone()).filter(|h| !h.is_empty()))
        .or_else(|| {
            let how = reads.depth.short_of(&asked)?;
            Some(format!(
                "a round before it read {how}, short of what this run asks"
            ))
        })
        .or_else(|| {
            let how = reads.depth.unlike(&asked)?;
            Some(format!("a round before it read {how} than this run"))
        })
        .or_else(|| {
            said(
                reads.depth.resumed,
                "a round before it was stopped and resumed, maybe on another host, model or version of craft",
            )
        })
        .or_else(|| {
            said(
                chain.untracked.is_empty() || chain.untracked != reads.untracked,
                "the untracked files, or those git is told not to watch, are not known to be the ones the lenses before read beside",
            )
        })
        .or_else(|| other_records(chain, reads.given.as_ref()))
}

/// Settles where each planned dispatch of `run` starts, once, before its first lens round.
pub(crate) fn settle(run: &mut RunState, profiles: &[Profile]) {
    let mut narrow = std::mem::take(&mut run.rounds.narrow);
    if !narrow.settled
        && let Some(prior) = &narrow.prior
    {
        let all = planned(run, profiles);
        let mut ground = Ground {
            cwd: Path::new(&run.context.repo),
            range: &run.diff.merge_base,
            round: narrow.round,
            planned: all.iter().map(Dispatch::key).collect(),
            touched: BTreeMap::new(),
            moved: BTreeMap::new(),
        };
        for d in all {
            match ground.start(&d, &prior.reads) {
                Ok(start) => narrow.starts.insert(d.key(), start).map(drop),
                Err(why) => narrow.whole.insert(d.key(), why).map(drop),
            };
        }
        for (commit, t) in ground.touched {
            narrow
                .touched
                .extend(t.map(|Touched { since, .. }| (commit, since)));
        }
        narrow.settled = true;
    }
    run.rounds.narrow = narrow;
}

/// The paths touched since a commit, and those touched in the round's range up to it.
#[derive(Debug, Clone)]
pub(super) struct Touched {
    pub since: Vec<String>,
    pub before: Vec<String>,
}

/// What the start of a dispatch is judged by.
pub(super) struct Ground<'a> {
    pub cwd: &'a Path,
    /// The commit the round's range starts at.
    pub range: &'a str,
    /// The incomplete round before.
    pub round: u32,
    /// The keys of the dispatches this round plans.
    pub planned: BTreeSet<String>,
    /// What git said of each commit asked of; `None` when it could not say.
    pub touched: BTreeMap<String, Option<Touched>>,
    /// The paths that differ between each commit a reading started at and the range's start, as a
    /// merge of the trunk moves it; `None` when git could not say.
    pub moved: BTreeMap<String, Option<Vec<String>>>,
}

impl Ground<'_> {
    fn touched(&mut self, commit: &str) -> Option<&Touched> {
        let (cwd, range) = (self.cwd, self.range);
        let read = || {
            let since = git::touched(cwd, commit, None).ok()?;
            let before = git::touched(cwd, range, Some(commit)).ok()?;
            Some(Touched { since, before })
        };
        self.touched
            .entry(commit.to_owned())
            .or_insert_with(read)
            .as_ref()
    }

    /// The file of `d` that is not where the range starts what it was at `from`: the range now says
    /// of it what the reading from there did not, though the file itself may be as it was read.
    fn moved(&mut self, d: &Dispatch<'_>, from: &str) -> Result<Option<String>, String> {
        let (cwd, range) = (self.cwd, self.range);
        let moved = self
            .moved
            .entry(from.to_owned())
            .or_insert_with(|| git::touched(cwd, from, Some(range)).ok())
            .as_ref()
            .ok_or("git could not say what changed under it where this range starts")?;
        Ok(d.files().iter().find(|f| moved.contains(f)).cloned())
    }

    /// The files `reads` say `d` was read over that are not in its part now: its own, and those of
    /// a part of the same lens no dispatch has this round.
    fn left(&self, d: &Dispatch<'_>, reads: &[LensRead]) -> BTreeSet<String> {
        let mine = |r: &&LensRead| {
            let same = r.profile == d.profile.id && r.lens == d.lens;
            r.key() == d.key() || same && !self.planned.contains(&r.key())
        };
        let read = reads.iter().filter(mine).flat_map(|r| &r.files);
        read.filter(|f| !d.files().contains(f)).cloned().collect()
    }

    /// Where `d` starts by what `reads` say of it, or why it reads the whole range.
    pub fn start(&mut self, d: &Dispatch<'_>, reads: &[LensRead]) -> Result<Start, String> {
        let n = self.round;
        let read = reads
            .iter()
            .find(|r| r.key() == d.key())
            .ok_or_else(|| format!("round {n} left no complete read of it"))?;
        if !git::holds(self.cwd, self.range, &read.from) {
            return Err("it was not read from as far back as this round's range".into());
        }
        if !git::is_ancestor(self.cwd, &read.through) {
            return Err("the commit it was read through is not on HEAD's history".into());
        }
        if let Some(f) = self.moved(d, &read.from)? {
            return Err(format!(
                "`{f}` is not where this range starts what it was where it was read from"
            ));
        }
        let left = self.left(d, reads);
        let touched = self
            .touched(&read.through)
            .ok_or("git could not say what changed since it was read")?;
        let mut rules = d.plan.repo_rules.iter();
        if let Some(rule) = rules.find(|r| touched.since.contains(r) || !read.rules.contains(r)) {
            return Err(format!(
                "it was not judged by the repository's rules `{rule}` as they stand"
            ));
        }
        let mut files = Vec::new();
        for f in d.files() {
            let known = read.files.contains(f);
            // New to the part and not merely new to the change: what an earlier commit of the range
            // did to it, no dispatch of this key read.
            if !known && (touched.before.contains(f) || !touched.since.contains(f)) {
                return Err(format!("`{f}` was in the range but not in what it read"));
            }
            if touched.since.contains(f) {
                files.push(f.clone());
            }
        }
        // Restored to its base or deleted since: the range says nothing of it, and what is left may
        // rest on what it held.
        files.extend(left.into_iter().filter(|f| touched.since.contains(f)));
        Ok(Start {
            commit: read.through.clone(),
            from: read.from.clone(),
            round: read.round,
            files,
        })
    }
}
