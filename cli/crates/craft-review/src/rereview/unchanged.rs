//! A round with nothing new since the round it builds on: no commit and no change in what it
//! reviews since that round's head. It hands out no task — no lens, scout, adjudicator or judge —,
//! that round's verdict stands, its findings are carried as it left them, and it files no link of
//! its own, so the next round builds on that round still (realm @nick/craft, node #1054).

use serde::{Deserialize, Serialize};

use super::{Chain, PriorRun};
use crate::coverage::Exit;
use crate::ledger::LedgerRow;

/// The round this run found nothing new since.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unchanged {
    pub round: u32,
    pub head: String,
    /// That round's verdict as its state recorded it; `None` when it could not be read.
    pub verdict: Option<String>,
}

/// The note of a run that files no link of its own.
pub(crate) const NOT_FILED: &str = "this round is not filed for the branch's next round: nothing changed since the round it builds on, so the next round builds on that round";

/// What this run keeps of `prior`, found unchanged since: its round, head and verdict.
pub(super) fn of(prior: &PriorRun) -> Unchanged {
    Unchanged {
        round: prior.round,
        head: prior.head.clone(),
        verdict: crate::state::verdict_of(std::path::Path::new(&prior.dir)),
    }
}

/// The exit of a run `chain` found unchanged since its prior round: that round's verdict, or
/// INCOMPLETE when it could not be read — never an Approve the run did not inherit.
#[must_use]
pub fn exit(chain: &Chain) -> Option<Exit> {
    let u = chain.unchanged.as_ref()?;
    let head = crate::plain::line(&u.head)
        .chars()
        .take(12)
        .collect::<String>();
    let what = format!(
        "NOTHING CHANGED since round {} (head `{head}`): no new commit and no change in what this run reviews, so no lens ran",
        u.round
    );
    let Some(v) = &u.verdict else {
        let why = format!(
            "{what}, and round {}'s verdict could not be read, so this is not an approval",
            u.round
        );
        return Some(Exit {
            verdict: "INCOMPLETE (unchanged, prior verdict unread)".into(),
            line: format!("⚠️ INCOMPLETE — {why}"),
            not_run: Some(why),
            listed: None,
        });
    };
    Some(Exit {
        verdict: v.clone(),
        line: format!(
            "{v} — {what}; round {}'s verdict stands, and its open findings stay open as it left them",
            u.round
        ),
        not_run: None,
        listed: None,
    })
}

/// The ledger a run `chain` found unchanged leaves: the prior round's rows as it left them, its
/// tombstones after them.
#[must_use]
pub fn ledger(chain: &Chain) -> Vec<LedgerRow> {
    let priors = chain.priors.iter().map(|p| p.row.clone());
    priors.chain(chain.tombstones.iter().cloned()).collect()
}
