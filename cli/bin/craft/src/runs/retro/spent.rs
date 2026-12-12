//! What a run directory's task ledger says its processes spent ([`craft_step::ledger`]), for the
//! retro to price a run whose record carries no cost (realm @nick/craft, nodes #923, #892): the
//! tokens by part of every attempt whose host said them, an attempt that said none — or a line
//! that does not read — an unknown spend, never zero; the host's dollars only when every ledgered
//! attempt said a price, and a price of nothing on tokens spent is a host that knew no price.
//! Each settling of a task counts the asks since its retry count was last reset, its retries and
//! its first; in a ledger whose host driver writes attempts, a task whose settlings asked more
//! times than it has attempt lines — an attempt append that failed, a part that wrote none — has
//! that many unknown spends too. The count is a task's, not a life's, so it only bounds what is
//! missing from below: the asks of a life a stop put back unsettled are counted nowhere, and its
//! attempt lines can stand in for a later life's lost ones; a task that never settles and a round
//! killed before its lines were written are not seen at all. The ledger marks no such stop, so
//! these stay unseen here (realm @nick/craft, #954).

use std::collections::BTreeMap;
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
    let mut asked: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    for line in &read.lines {
        match line {
            Line::Attempt(a) => {
                asked.entry(&a.id).or_default().0 += u64::from(a.got != "refused");
                add(&mut s, a);
            }
            Line::Settled(x) => asked.entry(&x.id).or_default().1 += u64::from(x.retries) + 1,
            Line::Verified(_) => {}
        }
    }
    s.unknown += asked
        .values()
        .map(|(answered, wanted)| wanted.saturating_sub(*answered))
        .sum::<u64>();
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
