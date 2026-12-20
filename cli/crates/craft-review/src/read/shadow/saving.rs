//! What the reads a narrowing round would have skipped cost this round, from its task ledger
//! (realm @nick/craft, node #892): each task's price as its host said it, shared out over the files
//! it was given, the skipped files' share counted. Unknown — a task no host priced, a ledger that
//! does not read — is said so, never zero.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use craft_step::ledger::{self, Line};

use super::Pair;
use super::judge::skipped_by_task;
use crate::read::ReadEntry;

/// The dollars `pairs` cost, shared out over each task's files in `entries`, priced from the task
/// ledger in `dir`: `(Some(usd), "")` when every task they name was priced, else `(None, why)`;
/// `(None, "")` when nothing would narrow.
pub fn estimate(dir: &Path, pairs: &[Pair], entries: &[ReadEntry]) -> (Option<f64>, String) {
    if pairs.is_empty() {
        return (None, String::new());
    }
    let Ok(read) = ledger::read(dir) else {
        return (None, "the task ledger could not be read".into());
    };
    // A line that does not read may be an attempt whose price would go uncounted.
    if read.skipped > 0 {
        let why = format!("{} task ledger line(s) do not read", read.skipped);
        return (None, why);
    }
    let prices = prices(&read.lines);
    let mut total = 0.0;
    let mut unpriced = Vec::new();
    for (task, skipped) in skipped_by_task(pairs) {
        let given: BTreeSet<&str> = entries
            .iter()
            .filter(|e| e.task == task)
            .flat_map(|e| e.files.iter().map(|f| f.path.as_str()))
            .collect();
        match prices.get(task).copied().flatten() {
            Some(usd) if !given.is_empty() => total += usd * share(skipped.len(), given.len()),
            _ => unpriced.push(task.to_owned()),
        }
    }
    if unpriced.is_empty() {
        (Some(total), String::new())
    } else {
        let why = format!(
            "{} task(s) carry no price in the task ledger: {}",
            unpriced.len(),
            unpriced.join(", ")
        );
        (None, why)
    }
}

#[expect(clippy::cast_precision_loss, reason = "a file count is far below 2^52")]
fn share(part: usize, whole: usize) -> f64 {
    part as f64 / whole as f64
}

/// Each task's price, summed over its attempts; `None` when any attempt carried none or any
/// launched process never recorded its completion (realm @nick/craft, node #954).
fn prices(lines: &[Line]) -> BTreeMap<&str, Option<f64>> {
    let mut out: BTreeMap<&str, Option<f64>> = BTreeMap::new();
    for l in lines {
        let Line::Attempt(a) = l else { continue };
        // A request refused for its rate spent nothing the host said.
        if a.got == "refused" && a.cost_usd.is_none() {
            continue;
        }
        let slot = out.entry(a.id.as_str()).or_insert(Some(0.0));
        *slot = slot.zip(a.cost_usd).map(|(s, c)| s + c);
    }
    for l in ledger::unmatched_launches(lines) {
        out.insert(l.id.as_str(), None);
    }
    out
}
