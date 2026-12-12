//! What a run directory's task ledger says its processes spent ([`craft_step::ledger`]), for the
//! retro to price a run whose record carries no cost (realm @nick/craft, nodes #923, #892): the
//! tokens by part of every attempt whose host said them, an attempt that said none — or a line
//! that does not read — an unknown spend, never zero; so is a task settled with no attempt in a
//! ledger whose host driver writes them (its round's lines never reached the ledger); the host's
//! dollars only when every attempt said a price, and a price of nothing on tokens spent is a host
//! that knew no price. A process killed after it spent and before its round's lines were written
//! leaves no trace here: its task is asked again and settled by the attempt that answered.

use std::collections::BTreeSet;
use std::path::Path;

use craft_step::ledger::{self, Attempt, Line};
use craft_store::read::Skipped;
use craft_store::retro::ledger::Spent;

/// The dollars `a`'s host said: `None` when it said none, or nothing on tokens it spent.
fn usd(a: &Attempt) -> Option<f64> {
    let spent = a.tokens.is_some_and(|t| t.total > 0);
    a.cost_usd
        .filter(|c| c.is_finite() && !(spent && *c == 0.0))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a token count summed as the record's cost is"
)]
fn add(s: &mut Spent, a: &Attempt) {
    s.attempts += 1;
    match a.tokens {
        Some(t) => {
            let parts = [t.cache_read, t.cache_write, t.input, t.output];
            for (sum, n) in s.parts.iter_mut().zip(parts) {
                *sum += n as f64;
            }
        }
        None => s.unknown += 1,
    }
    s.usd = s.usd.zip(usd(a)).map(|(x, y)| x + y);
}

/// The spend `dir`'s ledger says; `None` when it has no ledger, its ledger holds no attempt — a
/// driver that writes none, the Claude Code Workflow's — or it cannot be read, said in `skipped`.
pub(super) fn of(dir: &Path, skipped: &mut Skipped) -> Option<Spent> {
    let file = ledger::file(dir).display().to_string();
    let read = match ledger::read(dir) {
        Ok(read) => read,
        Err(e) => {
            skipped.records.push((file, e.to_string()));
            return None;
        }
    };
    let mut s = Spent {
        usd: Some(0.0),
        ..Spent::default()
    };
    let (mut tried, mut settled) = (BTreeSet::new(), BTreeSet::new());
    for line in &read.lines {
        match line {
            Line::Attempt(a) => {
                tried.insert(a.id.as_str());
                add(&mut s, a);
            }
            Line::Settled(x) => {
                settled.insert(x.id.as_str());
            }
            Line::Verified(_) => {}
        }
    }
    let untried = settled.difference(&tried).count();
    s.unknown += u64::try_from(untried).unwrap_or(u64::MAX);
    if read.skipped > 0 {
        s.unknown += u64::try_from(read.skipped).unwrap_or(u64::MAX);
        let why = format!("{} line(s) of its task ledger do not read", read.skipped);
        skipped.records.push((file, why));
    }
    if s.unknown > 0 {
        s.usd = None;
    }
    (s.attempts > 0).then_some(s)
}

#[cfg(test)]
mod tests;
