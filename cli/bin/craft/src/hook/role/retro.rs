//! The session start's offer of a retro (realm @nick/craft, node #658): read from the run store's
//! index without an agent or the network — this repository's review runs of the hook's own craft
//! version since its last `retro` record, the retired rust-audit's per-crate slices aside — and said at most
//! once a day per repository ([`super::retro_offered`]), so a retro, which spends tokens, is
//! offered and never run unasked. Silenced by `CRAFT_RETRO_HOOK=0`, which craft's own task
//! subprocesses carry. A finished review of a release-please release PR — its index line marked
//! `release` — is an occasion of its own, read across craft versions: the release is reviewed by
//! the craft installed before it, and the session start after the update runs the release's own
//! (realm @nick/craft, node #763). The other occasions count the hook's own version alone, so an
//! older engine's history is not mixed into the new one's (node #658).

#[path = "retro_read.rs"]
mod retro_read;

use retro_read::read;

use super::{Ctx, iso, retro_offered};

pub const SWITCH: &str = "CRAFT_RETRO_HOOK";
const RUNS: usize = 20;
const UNCLEAN: usize = 3;
const DAYS: i64 = 14;
/// Fewer runs than this say too little for the time alone to offer a retro.
const DAYS_MIN_RUNS: usize = 5;
const DAY_MS: i64 = 86_400_000;

/// Why the offer is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// A release's review finished, on the pull request it names, if any.
    Release(Option<u64>),
    Runs,
    Unclean,
    Days(i64),
}

/// One review run: its time and verdict, as the index spells them, and the pull request it names.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub ts: String,
    pub verdict: String,
    pub pr: Option<u64>,
}

/// The repository's review runs since its last retro, oldest first: those of the version, and the
/// release reviews of any version.
#[derive(Debug, Default)]
pub struct Since {
    pub runs: Vec<Row>,
    pub releases: Vec<Row>,
    pub last_retro: Option<String>,
}

fn unclean(verdict: &str) -> bool {
    let v = verdict.to_lowercase();
    v.is_empty()
        || ["block", "incomplete", "partial coverage"]
            .iter()
            .any(|w| v.contains(w))
}

/// A review that came to a verdict: not stopped short (INCOMPLETE) and not without one.
fn finished(verdict: &str) -> bool {
    !verdict.is_empty() && !verdict.to_lowercase().contains("incomplete")
}

/// The day number of a store stamp (`2026-11-27T23-11-13Z`).
fn day_of(ts: &str) -> Option<i64> {
    iso::parse(ts.get(..10)?).map(|ms| ms.div_euclid(DAY_MS))
}

/// Whether, and why, `since` calls for a retro on day `today`.
#[must_use]
pub fn decide(since: &Since, today: i64) -> Option<Why> {
    let release = since.releases.iter().rev().find(|r| finished(&r.verdict));
    if let Some(r) = release {
        return Some(Why::Release(r.pr));
    }
    let n = since.runs.len();
    if n == 0 {
        return None;
    }
    if n >= RUNS {
        return Some(Why::Runs);
    }
    let last = since.runs.get(n.saturating_sub(UNCLEAN)..).unwrap_or(&[]);
    if last.len() == UNCLEAN && last.iter().all(|r| unclean(&r.verdict)) {
        return Some(Why::Unclean);
    }
    let anchor = since
        .last_retro
        .as_deref()
        .or(since.runs.first().map(|r| r.ts.as_str()));
    let days = today - anchor.and_then(day_of)?;
    (days >= DAYS && n >= DAYS_MIN_RUNS).then_some(Why::Days(days))
}

fn text(n: usize, version: &str, since: &Since, why: Why) -> String {
    let retro = since.last_retro.is_some();
    let from = if retro {
        "the last retro"
    } else {
        "the first of them"
    };
    let why = match why {
        Why::Release(pr) => {
            let pr = pr.map(|n| format!(" (PR #{n})")).unwrap_or_default();
            let since = if retro { " since the last retro" } else { "" };
            format!("a release's review{pr} finished in this repository{since}")
        }
        Why::Runs => {
            format!("{n} review run(s) of craft {version} in this repository since {from}")
        }
        Why::Unclean => format!(
            "{n} review run(s) of craft {version} in this repository since {from}, the last {UNCLEAN} without a clean verdict"
        ),
        Why::Days(d) => format!(
            "{n} review run(s) of craft {version} in this repository since {from}, {d} days ago"
        ),
    };
    format!(
        "craft: {why}. The craft:retro skill reads where their minutes and tokens went and what to change in the review profile; it spends tokens, so offer it to the user in one line and run it only if they agree. To silence this offer, set {SWITCH}=0."
    )
}

/// The offer for the repository filed under `key`, at most once a day; `None` to stay silent.
pub fn offer(ctx: &Ctx, key: &str, version: &str) -> Option<String> {
    if ctx.var(SWITCH) == "0" || key.is_empty() {
        return None;
    }
    let home = ctx.home.as_deref()?;
    let store = home.join(".craft").join("runs");
    if !store.join("index.jsonl").is_file() {
        return None;
    }
    let today = ctx.now.div_euclid(DAY_MS);
    if retro_offered::already(home, key, today) {
        return None;
    }
    let since = read(&store, key, version);
    let why = decide(&since, today)?;
    retro_offered::mark(home, key, today, DAYS);
    Some(text(since.runs.len(), version, &since, why))
}

#[cfg(test)]
#[path = "retro_tests.rs"]
mod tests;
