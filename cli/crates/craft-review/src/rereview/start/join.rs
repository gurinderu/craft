//! A run built on the prior round found: its number, whether it re-scans, its findings, and where
//! its lenses start reading (realm @nick/craft, node #982).

use std::path::Path;

use super::{quiet_deferrals, take_ledger};
use crate::chain::{self, Prior, RoundRecord};
use crate::git;
use crate::rereview::{Chain, PriorRun};

/// Why the whole diff is read again after an incomplete round that read the whole branch.
const INCOMPLETE_WHOLE: &str =
    "the prior round ended INCOMPLETE over the whole branch, so the whole diff is read again";

/// Where this run's lenses start when not at the prior round's head: an incomplete prior's own
/// start, so what it never finished is read again, and the base a `fresh` delta asked for, so
/// nothing it asked to read is left out — the earlier of the two when both stand. Empty when
/// neither does; `None` when an incomplete prior read the whole branch, so this run reads it whole.
fn since(cwd: &Path, record: &RoundRecord, asked_from: Option<&str>) -> Option<String> {
    let on = |c: &str| !c.is_empty() && git::is_ancestor(cwd, c);
    let unfinished = if record.incomplete {
        if !on(&record.from) {
            return None;
        }
        Some(record.from.as_str())
    } else {
        None
    };
    let asked = asked_from.filter(|a| on(a));
    Some(match (unfinished, asked) {
        (Some(a), Some(b)) => git::merge_base(cwd, a, b).unwrap_or_else(|_| a.to_owned()),
        (Some(c), None) | (None, Some(c)) => c.to_owned(),
        (None, None) => String::new(),
    })
}

/// Builds `chain` on `prior`.
pub(super) fn join(cwd: &Path, chain: &mut Chain, prior: Prior, full_every: u32) {
    let Prior {
        dir,
        record,
        joined,
        asked_from,
    } = prior;
    chain.round = record.round.saturating_add(1);
    if chain::periodic_rescan(chain.round, full_every) {
        chain.rescan = Some(format!(
            "every {full_every}th round (fullEvery={full_every}) reviews the whole diff again, so a defect an earlier round missed in code no fix touched is found"
        ));
    }
    let since = since(cwd, &record, asked_from.as_deref()).unwrap_or_else(|| {
        chain.rescan.get_or_insert_with(|| INCOMPLETE_WHOLE.into());
        String::new()
    });
    let mut quiet = quiet_deferrals(cwd, &record.ledger);
    quiet.extend(super::super::covered::quiet(
        cwd,
        &record.head,
        &record.ledger,
    ));
    chain.prior = Some(PriorRun {
        dir: dir.display().to_string(),
        round: record.round,
        head: record.head,
        joined,
        incomplete: record.incomplete,
        since,
    });
    take_ledger(chain, record.ledger, &quiet);
}
