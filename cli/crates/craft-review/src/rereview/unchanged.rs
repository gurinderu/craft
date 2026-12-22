//! A round with nothing new since the round it builds on, asked nothing the branch's rounds did not
//! already read: the same commit, over the same range, as closely, with the same records given. It
//! hands out no task — no lens, scout, adjudicator or judge —, that round's verdict stands, its
//! findings are carried as it left them, and it files no link of its own, so the next round builds
//! on that round still. When any of that does not hold, the whole diff is read again and the reason
//! names what (realm @nick/craft, node #1054).

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Chain, PriorRun};
use crate::coverage::Exit;
use crate::git::{self, Diff};
use crate::ledger::LedgerRow;
use crate::read::Held;

/// The round this run found nothing new since.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unchanged {
    pub round: u32,
    pub head: String,
    /// That round's verdict, as its link names it.
    pub verdict: String,
    /// The coverage gaps it named, which may be what held its verdict.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<String>,
}

/// The note of a run that files no link of its own.
pub(crate) const NOT_FILED: &str = "this round is not filed for the branch's next round: nothing changed since the round it builds on, so the next round builds on that round";

/// What this run keeps of its `prior` round when nothing changed since it and it covered what the
/// run asks; else why the whole diff is read again. `branch` is the change the run was asked to
/// review, whose range the branch's rounds must have read.
pub(super) fn of(
    cwd: &Path,
    chain: &Chain,
    prior: &PriorRun,
    branch: &Diff,
) -> Result<Unchanged, String> {
    let again = |why: String| {
        format!(
            "nothing this run reviews differs from the commit it would read on from, but {why}, so the whole diff is read again"
        )
    };
    if let Some(why) = moved(prior, branch) {
        return Err(again(why));
    }
    let n = prior.round;
    let covered = prior
        .covered
        .as_ref()
        .ok_or_else(|| again(format!("round {n} does not say what its rounds covered")))?;
    let asked = chain.depth.clone().unwrap_or_default();
    let shallow = covered.depth.short_of(&asked);
    let short = [
        covered.dirty.then(|| {
            "a round of the branch read uncommitted changes, which no commit holds".into()
        }),
        (!git::holds(cwd, &branch.merge_base, &covered.merge_base))
            .then(|| "the branch's rounds did not read from as far back as this run's base".into()),
        shallow.map(|how| format!("a round of the branch ran {how}, short of what this run asks")),
        covered
            .verdict
            .is_empty()
            .then(|| format!("round {n}'s link names no verdict")),
        prior
            .edited
            .then(|| format!("round {n}'s findings were edited since it filed them")),
        new_records(chain, n),
    ];
    if let Some(why) = short.into_iter().flatten().next() {
        return Err(again(why));
    }
    Ok(Unchanged {
        round: n,
        head: prior.head.clone(),
        verdict: covered.verdict.clone(),
        gaps: chain
            .prior_read
            .as_ref()
            .map(|r| r.capped.clone())
            .unwrap_or_default(),
    })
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

/// The records this run was given that round `n` did not have, as a reason names them, or that
/// they could not be read; `None` when it had them all.
fn new_records(chain: &Chain, n: u32) -> Option<String> {
    let Some(given) = &chain.given else {
        return Some("the memory records given to this run could not be read".into());
    };
    let read = chain.prior_read.as_ref();
    let had = read.and_then(|r| r.memory.as_deref()).unwrap_or_default();
    let fresh = |g: &&Held| !had.iter().any(|h| h.as_given(g));
    let new: Vec<&str> = given.iter().filter(fresh).map(Held::label).collect();
    let first = new.first()?;
    let more = match new.len() {
        1 => String::new(),
        n => format!(" and {} more", n - 1),
    };
    Some(format!(
        "this run is given a memory record round {n} did not have as it stands (`{first}`{more})"
    ))
}

/// The exit of a run `chain` found unchanged since its prior round: that round's verdict.
#[must_use]
pub fn exit(chain: &Chain) -> Option<Exit> {
    let u = chain.unchanged.as_ref()?;
    let head = crate::plain::line(&u.head)
        .chars()
        .take(12)
        .collect::<String>();
    let (n, v) = (u.round, crate::plain::line(&u.verdict));
    let open = chain.priors.iter().any(|p| p.row.disposition == "open");
    let open = if open {
        ", and its open findings stay open as it left them"
    } else {
        ""
    };
    Some(Exit {
        verdict: u.verdict.clone(),
        line: format!(
            "{v} — NOTHING CHANGED since round {n} (head `{head}`): HEAD is that commit and the branch's rounds covered what this run asks, so no lens ran; round {n}'s verdict stands{open}{}. Records added to the project's memory since round {n} were not applied. `fullEvery=1` reads the whole diff again, `fresh` in a new chain",
            held_by(chain, u)
        ),
        not_run: None,
        listed: None,
    })
}

/// Where the inherited verdict's own run says what it did and did not do, its degraded notes among
/// them, and the coverage gaps it named, which may be what held it short of Approve.
fn held_by(chain: &Chain, u: &Unchanged) -> String {
    let gaps = if u.gaps.is_empty() {
        String::new()
    } else {
        format!("; it named: {}", crate::plain::line(&u.gaps.join("; ")))
    };
    let dir = chain.prior.as_ref().map(|p| p.dir.as_str());
    let report = Path::new(dir.unwrap_or_default()).join("report.md");
    let report = crate::plain::line(&report.display().to_string());
    format!("{gaps}; its report is `{report}`")
}

/// Why a run found unchanged has nothing of its own to post: the run whose findings are published
/// instead. `None` for any other run.
pub(crate) fn not_posted(chain: &Chain) -> Option<String> {
    let u = chain.unchanged.as_ref()?;
    let dir = chain.prior.as_ref().map(|p| p.dir.as_str());
    Some(format!(
        "nothing was posted: nothing changed since round {0}, so this run found nothing of its own; round {0}'s findings, if they are not on the PR yet, are published with `craft review comment --run {1}`",
        u.round,
        dir.unwrap_or_default()
    ))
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
