//! A task's row, joined from its ledger lines: the binary's `settled` line, each `attempt` a host
//! driver wrote of it, and the run's `verified` tiers.

use std::collections::{BTreeMap, BTreeSet};

use craft_step::ledger::{Attempt, Line, Settled, Tokens, Verified};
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

fn sum(attempts: &[&Attempt]) -> (Option<Tokens>, Option<f64>) {
    if attempts.is_empty() {
        return (None, None);
    }
    let mut t = Tokens::default();
    for a in attempts {
        let Some(s) = a.tokens else {
            return (None, None);
        };
        t.input += s.input;
        t.output += s.output;
        t.cache_read += s.cache_read;
        t.cache_write += s.cache_write;
        t.total += s.total;
    }
    let cost = attempts.iter().map(|a| a.cost_usd).sum::<Option<f64>>();
    (Some(t), cost)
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

/// The row of task `id`, from its `settled` line and its attempts.
fn row_of(
    s: &Source,
    (settled, attempts): (Option<&Settled>, &[&Attempt]),
    tiers: Option<&Verified>,
) -> Row {
    let task = settled.map(|x| &x.task);
    let (tokens, cost_usd) = sum(attempts);
    let said: BTreeSet<String> = attempts.iter().flat_map(|a| a.models.clone()).collect();
    let asked: BTreeSet<String> = attempts.iter().filter_map(|a| a.model.clone()).collect();
    let found = settled.and_then(|x| x.findings.as_ref());
    let first = attempts.first();
    Row {
        run: s.dir.display().to_string(),
        record: s.record.clone(),
        id: settled.map_or_else(
            || first.map(|a| a.id.clone()).unwrap_or_default(),
            |x| x.id.clone(),
        ),
        label: settled.map_or_else(
            || first.map(|a| a.label.clone()).unwrap_or_default(),
            |x| x.label.clone(),
        ),
        kind: task.and_then(|t| field(t, "kind")).map(str::to_owned),
        lens: task.and_then(|t| Some(format!("{}:{}", field(t, "profile")?, field(t, "lens")?))),
        round: task.and_then(|t| t.get("round")?.as_u64()),
        backend: joined(attempts.iter().map(|a| a.backend.clone()).collect())
            .or_else(|| s.runtime.clone()),
        model: joined(said)
            .or_else(|| joined(asked))
            .or_else(|| settled.map(|x| x.tier.clone()))
            .or_else(|| first.map(|a| a.tier.clone())),
        files: settled.and_then(|x| x.size).map(|z| z.files),
        lines: settled.and_then(|x| x.size).and_then(|z| z.lines),
        prompt_bytes: settled.map(|x| x.prompt_bytes),
        attempts: count(attempts.len()),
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

/// Every task of a run's ledger `lines`, in the order its first line names it.
pub(crate) fn rows(s: &Source, lines: &[Line]) -> Vec<Row> {
    let mut order: Vec<&str> = Vec::new();
    let mut settled: BTreeMap<&str, &Settled> = BTreeMap::new();
    let mut attempts: BTreeMap<&str, Vec<&Attempt>> = BTreeMap::new();
    let mut tiers = None;
    for line in lines {
        let id = match line {
            Line::Attempt(a) => {
                attempts.entry(&a.id).or_default().push(a);
                a.id.as_str()
            }
            Line::Settled(x) => {
                settled.insert(&x.id, x);
                x.id.as_str()
            }
            Line::Verified(v) => {
                tiers = Some(v);
                continue;
            }
        };
        if !order.contains(&id) {
            order.push(id);
        }
    }
    order
        .into_iter()
        .map(|id| {
            let tried = attempts.get(id).map_or(&[][..], Vec::as_slice);
            row_of(s, (settled.get(id).copied(), tried), tiers)
        })
        .collect()
}
