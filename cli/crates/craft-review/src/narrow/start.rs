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

/// Why nothing git says of `run`'s tree tells where its lenses may start; `None` when it does.
fn unsure(run: &RunState) -> Option<&'static str> {
    if !run.context.top.is_empty() {
        Some(
            "this run started below the repository's top, where git reads a file's path from another place",
        )
    } else if crate::resume::unmoved_in(&run.diff, Path::new(&run.context.repo)).is_err() {
        Some("the tree moved after this run started, or git could not say")
    } else {
        None
    }
}

/// Settles where each planned dispatch of `run` starts, once, before its first lens round.
pub(crate) fn settle(run: &mut RunState, profiles: &[Profile]) {
    let mut narrow = std::mem::take(&mut run.rounds.narrow);
    if !narrow.settled
        && narrow.prior.is_some()
        && let Some(why) = unsure(run)
    {
        narrow.prior = None;
        why.clone_into(&mut narrow.held);
    }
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
            renamed: BTreeMap::new(),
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

/// Renamed files, each new path with its old one.
type Renames = BTreeMap<String, String>;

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
    /// The files renamed in each range asked of, new path to old, by its two ends; `None` when git
    /// could not say.
    pub renamed: BTreeMap<(String, Option<String>), Option<Renames>>,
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

    /// The files renamed from `from` to `to`, the working tree when `None`.
    fn renamed(&mut self, from: &str, to: Option<&str>) -> Result<Renames, String> {
        let cwd = self.cwd;
        self.renamed
            .entry((from.to_owned(), to.map(str::to_owned)))
            .or_insert_with(|| git::renamed(cwd, from, to).ok())
            .clone()
            .ok_or_else(|| "git could not say which files were renamed".into())
    }

    /// The old paths of the files of `d` renamed in this range, or in the ranges `mine` read them
    /// over: no list of `d`'s files names them. An error when one was not read as the rename, or
    /// the plain change, this range says it is.
    fn sources(&mut self, d: &Dispatch<'_>, mine: &[&LensRead]) -> Result<Vec<String>, String> {
        let now = self.renamed(self.range, None)?;
        let mut old: Vec<String> = d
            .files()
            .iter()
            .filter_map(|f| now.get(f))
            .cloned()
            .collect();
        for r in mine {
            let then = self.renamed(&r.from, Some(&r.through))?;
            let both = |f: &&String| d.files().contains(f);
            if let Some(f) = r
                .files
                .iter()
                .filter(both)
                .find(|f| then.get(*f) != now.get(*f))
            {
                return Err(format!(
                    "`{f}` was read as a rename this range does not show, or not as the one it does"
                ));
            }
            old.extend(r.files.iter().filter_map(|f| then.get(f)).cloned());
        }
        Ok(old)
    }

    /// The file of `files` that is not where the range starts what it was at `from`: the range now
    /// says of it what the reading from there did not, though the file itself may be as it was read.
    fn moved(&mut self, files: &[String], from: &str) -> Result<Option<String>, String> {
        let (cwd, range) = (self.cwd, self.range);
        let moved = self
            .moved
            .entry(from.to_owned())
            .or_insert_with(|| git::touched(cwd, from, Some(range)).ok())
            .as_ref()
            .ok_or("git could not say what changed under it where this range starts")?;
        Ok(files.iter().find(|f| moved.contains(f)).cloned())
    }

    /// The readings `d` leans on: its own, and those of a part of the same lens no dispatch has this
    /// round.
    fn mine<'r>(&self, d: &Dispatch<'_>, reads: &'r [LensRead]) -> Vec<&'r LensRead> {
        let mine = |r: &&LensRead| {
            let same = r.profile == d.profile.id && r.lens == d.lens;
            r.key() == d.key() || same && !self.planned.contains(&r.key())
        };
        reads.iter().filter(mine).collect()
    }

    /// Where `d` starts by what `reads` say of it, or why it reads the whole range.
    pub fn start(&mut self, d: &Dispatch<'_>, reads: &[LensRead]) -> Result<Start, String> {
        let n = self.round;
        let read = reads
            .iter()
            .find(|r| r.key() == d.key())
            .ok_or_else(|| format!("round {n} left no complete read of it"))?;
        if d.profile.security_floor(d.lens) {
            return Err("a security lens is never narrowed".into());
        }
        if !git::holds(self.cwd, self.range, &read.from) {
            return Err("it was not read from as far back as this round's range".into());
        }
        if !git::is_ancestor(self.cwd, &read.through) {
            return Err("the commit it was read through is not on HEAD's history".into());
        }
        let mine = self.mine(d, reads);
        let sources = self.sources(d, &mine)?;
        if let Some(f) = self.moved(&[d.files(), &sources].concat(), &read.from)? {
            return Err(format!(
                "`{f}` is not where this range starts what it was where it was read from"
            ));
        }
        let touched = self
            .touched(&read.through)
            .ok_or("git could not say what changed since it was read")?;
        if let Some(f) = sources.iter().find(|f| touched.since.contains(f)) {
            return Err(format!(
                "`{f}`, which a file of its part was renamed from, changed since it was read"
            ));
        }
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
        // In no part now, restored to its base or deleted since: the range says nothing of it, and
        // what is left may rest on what it held.
        let left: BTreeSet<&String> = mine.iter().flat_map(|r| &r.files).collect();
        let left = left.into_iter().filter(|f| !d.files().contains(f));
        files.extend(left.filter(|f| touched.since.contains(f)).cloned());
        Ok(Start {
            commit: read.through.clone(),
            from: read.from.clone(),
            round: read.round,
            files,
        })
    }
}
