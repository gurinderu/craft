//! A task's row, from the binary's `settled` line, each `attempt` a host driver wrote of it, and
//! the run's `verified` tiers.

use std::collections::{BTreeMap, BTreeSet};

use craft_step::ledger::{Attempt, Launched, Settled, Tokens, Verified};
use serde::Serialize;
use serde_json::Value;

use super::Source;

/// One task of one run.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Row {
    pub(crate) run: String,
    pub(crate) record: Option<String>,
    pub(crate) id: String,
    pub(crate) label: String,
    /// What it was for: `lens`, `scout`, `verify`, …
    pub(crate) kind: Option<String>,
    /// `profile:lens`, for a lens.
    pub(crate) lens: Option<String>,
    pub(crate) round: Option<u64>,
    /// The hosts that ran it, else the host its run's record names.
    pub(crate) backend: Option<String>,
    /// The models its host said answered, else the one asked for, else the tier.
    pub(crate) model: Option<String>,
    pub(crate) files: Option<u64>,
    pub(crate) lines: Option<u64>,
    pub(crate) prompt_bytes: Option<u64>,
    /// The processes a host driver wrote of it; 0 under a driver that writes none.
    pub(crate) attempts: u64,
    /// Every attempt's tokens summed; `None` unless every attempt's host said its spend.
    pub(crate) tokens: Option<Tokens>,
    pub(crate) cost_usd: Option<f64>,
    /// `answered`, `retried`, `died`, `abandoned`; `None` while it was not settled.
    pub(crate) outcome: Option<String>,
    pub(crate) raised: Option<u64>,
    pub(crate) by_severity: Option<BTreeMap<String, u64>>,
    /// Its raised findings that settled confirmed, by their keys; `None` before the run's tiers.
    pub(crate) confirmed: Option<u64>,
}

/// Two spends' tokens added part by part; `None` when a part's sum is past what a count holds.
fn added(a: Tokens, b: Tokens) -> Option<Tokens> {
    Some(Tokens {
        input: a.input.checked_add(b.input)?,
        output: a.output.checked_add(b.output)?,
        cache_read: a.cache_read.checked_add(b.cache_read)?,
        cache_write: a.cache_write.checked_add(b.cache_write)?,
        total: a.total.checked_add(b.total)?,
    })
}

/// Every attempt's spend summed: the tokens known only when every attempt said them and no part's
/// sum is past what a count holds, the price only when every attempt said one and the sum is a
/// finite number (realm @nick/craft, node #892).
fn sum(attempts: &[&Attempt]) -> (Option<Tokens>, Option<f64>) {
    if attempts.is_empty() {
        return (None, None);
    }
    let tokens = attempts
        .iter()
        .try_fold(Tokens::default(), |t, a| added(t, a.tokens?));
    let cost = attempts
        .iter()
        .map(|a| a.cost_usd)
        .sum::<Option<f64>>()
        .filter(|c| c.is_finite());
    (tokens, cost)
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

fn joined(set: BTreeSet<String>) -> Option<String> {
    (!set.is_empty()).then(|| set.into_iter().collect::<Vec<_>>().join("+"))
}

fn field<'v>(task: &'v Value, k: &str) -> Option<&'v str> {
    task.get(k).and_then(Value::as_str)
}

/// The row of one task, from its `settled` line, its completed `attempts`, and any unmatched
/// `launches` whose completion was never recorded (realm @nick/craft, node #954).
pub(super) fn row_of(
    s: &Source,
    (settled, attempts, unmatched): (Option<&Settled>, &[&Attempt], &[&Launched]),
    tiers: Option<&Verified>,
) -> Row {
    let task = settled.map(|x| &x.task);
    let (tokens, cost_usd) = if unmatched.is_empty() {
        sum(attempts)
    } else {
        (None, None)
    };
    let said: BTreeSet<String> = attempts.iter().flat_map(|a| a.models.clone()).collect();
    let asked: BTreeSet<String> = attempts
        .iter()
        .filter_map(|a| a.model.clone())
        .chain(unmatched.iter().filter_map(|l| l.model.clone()))
        .collect();
    let found = settled.and_then(|x| x.findings.as_ref());
    let first_attempt = attempts.first();
    let first_launch = unmatched.first();
    Row {
        run: s.dir.display().to_string(),
        record: s.record.clone(),
        id: settled.map_or_else(
            || {
                first_attempt
                    .map(|a| a.id.clone())
                    .or_else(|| first_launch.map(|l| l.id.clone()))
                    .unwrap_or_default()
            },
            |x| x.id.clone(),
        ),
        label: settled.map_or_else(
            || {
                first_attempt
                    .map(|a| a.label.clone())
                    .or_else(|| first_launch.map(|l| l.label.clone()))
                    .unwrap_or_default()
            },
            |x| x.label.clone(),
        ),
        kind: task.and_then(|t| field(t, "kind")).map(str::to_owned),
        lens: task.and_then(|t| Some(format!("{}:{}", field(t, "profile")?, field(t, "lens")?))),
        round: task.and_then(|t| t.get("round")?.as_u64()),
        backend: joined(
            attempts
                .iter()
                .map(|a| a.backend.clone())
                .chain(unmatched.iter().map(|l| l.backend.clone()))
                .collect(),
        )
        .or_else(|| s.runtime.clone()),
        model: joined(said)
            .or_else(|| joined(asked))
            .or_else(|| settled.map(|x| x.tier.clone()))
            .or_else(|| first_attempt.map(|a| a.tier.clone()))
            .or_else(|| first_launch.map(|l| l.tier.clone())),
        files: settled.and_then(|x| x.size).map(|z| z.files),
        lines: settled.and_then(|x| x.size).and_then(|z| z.lines),
        prompt_bytes: settled.map(|x| x.prompt_bytes),
        attempts: count(attempts.len() + unmatched.len()),
        tokens,
        cost_usd,
        outcome: settled.and_then(|x| {
            serde_json::to_value(x.outcome)
                .ok()?
                .as_str()
                .map(str::to_owned)
        }),
        raised: found.map(|f| count(f.keys.len())),
        by_severity: found.map(|f| f.by_severity.clone()),
        confirmed: found.zip(tiers).map(|(f, v)| {
            let confirmed = |k: &&String| v.tiers.get(*k).is_some_and(|t| t == "confirmed");
            count(f.keys.iter().filter(confirmed).count())
        }),
    }
}
