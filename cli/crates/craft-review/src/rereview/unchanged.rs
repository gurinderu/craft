//! A round with nothing new since the round it builds on, asked nothing the branch's rounds did not
//! already read: the same commit, over the same range, as closely and by the same means, with the
//! same records given, no open finding that round left with no judgement that stands — its
//! adjudicator gave no valid answer or could not tell, or no red team verified the lower severity
//! it gave —, no gate handed to it that is not green, and since that round started no run on that
//! commit ended by a red gate and no other finished there. It hands out no task — no lens, scout,
//! adjudicator or judge —, gives that round's verdict, an Approve as a Warning since it read
//! nothing (`report/reduced_cap.rs`), carries its findings as it left them, and files no link of
//! its own, so the next round builds on that round, and its Approve, still. When any of that does
//! not hold, the whole diff is read again and the reason names what (realm @nick/craft, node
//! #1054).

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Chain, Fate, PriorFinding, PriorRun};
use crate::absorbed;
use crate::chain::cover::Given;
use crate::chain::{Covered, Depth};
use crate::gate::{Gate, alone};
use crate::git::{self, Diff};
use crate::ledger::LedgerRow;
use crate::state::{self, Phase};

mod beside;
mod filed;
mod said;
mod unfiled;

pub use said::exit;
pub(crate) use said::not_posted;

/// The round this run found nothing new since.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unchanged {
    pub round: u32,
    pub head: String,
    /// That round's verdict, as its link names it: this run's own is at most Warning.
    pub verdict: String,
    /// That verdict is of the commits that round read since the one before it, which held nothing
    /// for a lens: no round's reading of the whole change stands behind it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub of_fixes: bool,
    /// The coverage gaps it named, which may be what held its verdict.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<String>,
}

/// The note of a run that files no link of its own.
pub(crate) const NOT_FILED: &str = "this round is not filed for the branch's next round: nothing changed since the round it builds on, so the next round builds on that round";

/// What this run keeps of its `prior` round when nothing changed since it and it covered what the
/// run asks; else why the whole diff is read again. `branch` is the change the run was asked to
/// review, whose range the branch's rounds must have read; `delta`, that it asked for it as one.
pub(super) fn of(
    cwd: &Path,
    chain: &Chain,
    prior: &PriorRun,
    (branch, delta): (&Diff, bool),
) -> Result<Unchanged, String> {
    let why = match (moved(prior, branch), &prior.covered) {
        (Some(why), _) => why,
        (None, None) => format!("round {} does not say what its rounds covered", prior.round),
        (None, Some(covered)) => {
            let range = unread(cwd, covered, branch, delta);
            let short = range.or_else(|| short_of(chain, prior, covered));
            match short.or_else(|| since(chain, prior, branch)) {
                Some(why) => why,
                None => return Ok(kept(chain, prior, covered)),
            }
        }
    };
    Err(format!(
        "nothing this run reviews differs from the commit it would read on from, but {why}, so the whole diff is read again"
    ))
}

/// The verdict of `prior`, with the gaps it named.
fn kept(chain: &Chain, prior: &PriorRun, covered: &Covered) -> Unchanged {
    let read = chain.prior_read.as_ref();
    Unchanged {
        round: prior.round,
        head: prior.head.clone(),
        verdict: covered.verdict.clone(),
        of_fixes: covered.of_fixes,
        gaps: read.map_or_default(|r| r.capped.clone()),
    }
}

/// What of the range of `branch` the rounds that `covered` it did not read, `None` when they read
/// it all.
fn unread(cwd: &Path, covered: &Covered, branch: &Diff, delta: bool) -> Option<String> {
    let base = &branch.merge_base;
    // A delta leaves out what a merge brought itself, as the rounds did.
    let brought = |p: &String| !delta && !git::holds(cwd, base, p);
    let why = if covered.dirty {
        "a round of the branch read uncommitted changes, which no commit holds"
    } else if !git::holds(cwd, base, &covered.merge_base) {
        "the branch's rounds did not read from as far back as this run's base"
    } else if covered.brought.iter().any(brought) {
        "a round of the branch left out what a merge of the trunk brought, which this run's base takes in"
    } else {
        return None;
    };
    Some(why.into())
}

/// What the run asks past what the rounds before it `covered`, or what no longer stands of their
/// last one, `prior`; `None` when its verdict answers the run.
fn short_of(chain: &Chain, prior: &PriorRun, covered: &Covered) -> Option<String> {
    let n = prior.round;
    let asked = chain.depth.clone().unwrap_or_default();
    if let Some(why) = read_less(&covered.depth, &asked) {
        return Some(why);
    }
    if covered.depth.resumed {
        return Some(
            "a round of the branch was stopped and resumed, maybe on another host, model or version of craft"
                .into(),
        );
    }
    if state::phase_of(Path::new(&prior.dir)) != Some(Phase::Done) {
        return Some(format!("round {n}'s run did not come to its end"));
    }
    if covered.verdict.is_empty() {
        return Some(format!("round {n}'s link names no verdict"));
    }
    if prior.edited {
        return Some(format!(
            "round {n}'s findings were edited since it filed them"
        ));
    }
    if let Some(why) = unjudged(n, &chain.priors) {
        return Some(why);
    }
    if !beside(chain, covered) {
        return Some(
            "the untracked files, or those git is told not to watch, are not known to be the ones the branch's rounds read beside"
                .into(),
        );
    }
    other_records(chain, covered.given.as_ref())
}

/// How round `n` left one of `priors` still to be judged: its adjudicator gave no valid answer or
/// could not tell, or no red team verified the lower severity it gave; `None` when every judgement
/// stands. One its author dismissed since is no check left to make.
fn unjudged(n: u32, priors: &[PriorFinding]) -> Option<String> {
    let mut open = priors.iter().filter(|p| p.fate == Fate::Pending);
    let cause = open.find_map(|p| absorbed::unjudged(&p.row.why))?;
    Some(format!(
        "round {n} left an open finding with no judgement that stands: {cause}"
    ))
}

/// How a round that read at `depth` read less closely, or otherwise, than `asked`.
fn read_less(depth: &Depth, asked: &Depth) -> Option<String> {
    let short = depth.short_of(asked);
    let short =
        short.map(|how| format!("a round of the branch ran {how}, short of what this run asks"));
    let unlike = || depth.unlike(asked);
    short.or_else(|| unlike().map(|how| format!("a round of the branch ran {how} than this run")))
}

/// Why a run with nothing but a rebase since `prior` reads the whole diff again: it asks for a
/// closer reading, or for other lenses, than the branch's rounds gave their commits; `None` when it
/// does not. Only the reading asked counts, since no verdict is taken over (realm @nick/craft, node
/// #1059).
pub(super) fn asks_more(chain: &Chain, prior: &PriorRun) -> Option<String> {
    let asked = chain.depth.clone()?.of_reading();
    let why = read_less(&prior.covered.as_ref()?.depth, &asked)?;
    Some(format!(
        "nothing this run reviews came after the rebase its chain was carried over, but {why}, so the whole diff is read again"
    ))
}

/// What came of the commit beside `prior`, or of the gate handed to a run of `branch`, that ends its
/// verdict. After what the round itself says, as it reads the other runs' files.
fn since(chain: &Chain, prior: &PriorRun, branch: &Diff) -> Option<String> {
    let unanswered = handed(chain, branch).filter(|g| !g.answered());
    unanswered
        .map(|g| {
            let why = Some(g.skipped).filter(|w| !w.is_empty());
            let why = why.map(|w| format!(": {}", crate::plain::line(&w)));
            format!(
                "the gate handed to this run (`--gate-from`) established nothing{}",
                why.unwrap_or_default()
            )
        })
        .or_else(|| unfiled::since(chain, prior))
        .or_else(|| filed::since(chain, prior))
}

/// The gate handed to the run (`--gate-from`), as it answers for the change `branch` it was asked
/// to review; `None` when it was handed none.
fn handed(chain: &Chain, branch: &Diff) -> Option<Gate> {
    let from = chain.gate_from.as_deref()?;
    Some(alone::taken(from, branch).0)
}

/// Why a run handed a red gate keeps no verdict: it ends at that gate, over the very change
/// `branch` the gate judged, as a wider one would refuse it.
pub(super) fn red_handed(chain: &Chain, branch: &Diff) -> Option<String> {
    handed(chain, branch)?.exit()?;
    Some("the gate handed to this run (`--gate-from`) is red".into())
}

/// Whether the run starts beside the very files git says nothing of that every round read beside.
fn beside(chain: &Chain, covered: &Covered) -> bool {
    !chain.untracked.is_empty() && covered.untracked == chain.untracked
}

/// Why the run does not stand on the very commit its finished `prior` round read, `None` when it
/// does.
fn moved(prior: &PriorRun, branch: &Diff) -> Option<String> {
    let n = prior.round;
    if prior.incomplete {
        Some(format!("round {n} ended INCOMPLETE"))
    } else if !prior.since.is_empty() {
        Some("it was asked to read on from an earlier round's head".into())
    } else if branch.head != prior.head {
        Some(format!(
            "HEAD is another commit than the one round {n} read"
        ))
    } else if branch.dirty {
        Some("the working tree holds uncommitted changes".into())
    } else {
        None
    }
}

/// How the records this run is given are not those the rounds before it were (`then`), a new one or
/// a withdrawn one, or that either could not be read; `None` when they are the same.
pub(crate) fn other_records(chain: &Chain, then: Option<&Given>) -> Option<String> {
    let Some(now) = &chain.given else {
        return Some("the memory records given to this run could not be read".into());
    };
    let Some(then) = then else {
        return Some(
            "the branch's rounds were not given the same memory records, or one's could not be read"
                .into(),
        );
    };
    let new = beyond(now, then).map(|r| {
        format!(
            "this run is given a memory record the branch's rounds did not have as it stands ({r})"
        )
    });
    let gone = beyond(then, now)
        .map(|r| format!("this run is not given a memory record the branch's rounds were ({r})"));
    new.or(gone)
}

/// The records of `given` that are not among `known`, the first by its id; `None` when all are.
fn beyond(given: &Given, known: &Given) -> Option<String> {
    let mut only = given.iter().filter(|(by, _)| !known.contains_key(*by));
    let (_, first) = only.next()?;
    Some(match only.count() {
        0 => format!("`{first}`"),
        n => format!("`{first}` and {n} more"),
    })
}

/// The ledger a run `chain` found unchanged leaves: the prior round's rows as it left them, its
/// tombstones after them.
#[must_use]
pub fn ledger(chain: &Chain) -> Vec<LedgerRow> {
    let priors = chain.priors.iter().map(|p| p.row.clone());
    priors.chain(chain.tombstones.iter().cloned()).collect()
}

#[cfg(test)]
mod tests;
