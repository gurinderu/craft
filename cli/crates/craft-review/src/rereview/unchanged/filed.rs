//! Whether another round of this chain filed its outcome on the very commit a round read since that
//! round started: the newest round is the one started last, so one begun before it and finished
//! after it, or stopped and resumed since, may hold findings it never saw (realm @nick/craft, node
//! #1054).

use std::path::Path;

use serde::Deserialize;

use super::beside::{self, Said};
use crate::chain::{Key, read_record, record_path};
use crate::rereview::{Chain, PriorRun};

/// Why the verdict of `prior` no longer stands for `chain`: another round's link filed on its commit
/// since it started, whatever that one's verdict, or one that cannot be read and may be such. The
/// round read for it starts later, so each counts once.
pub(super) fn since(chain: &Chain, prior: &PriorRun) -> Option<String> {
    let n = prior.round;
    let own = Path::new(&prior.dir).file_name();
    let said = |run: &Path, started| {
        if run.file_name() == own {
            return Said::Nothing;
        }
        let link = record_path(run);
        // By the time it was filed, which an edit of its rows since does not move.
        read_record(run).map_or_else(
            || beside::since((run, &link), started, |text| told(text, chain, &prior.head)),
            |r| {
                let of = Key {
                    repo: &r.repo,
                    branch: &r.branch,
                    scope: &r.scope,
                };
                if ours(of, &r.head, chain, &prior.head) && r.finished_at_ms >= started {
                    Said::Ended
                } else {
                    Said::Nothing
                }
            },
        )
    };
    beside::find(prior, said, |said, at| match said {
        Said::Nothing => None,
        Said::Ended => Some(format!(
            "another round of the branch filed its outcome on this very commit since round {n} started (run {at})"
        )),
        Said::Unreadable => Some(format!(
            "the round link of a run since round {n} started cannot be read by this craft, so it may be another round's on this commit (run {at})"
        )),
    })
}

/// Whose round a link is, whatever craft wrote it.
#[derive(Deserialize)]
struct Only {
    repo: String,
    branch: String,
    #[serde(default)]
    scope: String,
    head: String,
}

/// Whether the round on `head` keyed `of` is one of `chain` on the commit `at`.
fn ours(of: Key<'_>, head: &str, chain: &Chain, at: &str) -> bool {
    let branch = chain.branch.as_deref() == Some(of.branch);
    head == at && branch && of.repo == chain.repo && of.scope == chain.scope
}

/// What the link `text`, none this craft reads, says of a round of `chain` on `head`.
fn told(text: &str, chain: &Chain, head: &str) -> Said {
    if let Some(said) = beside::unnamed(text, head) {
        return said;
    }
    let Ok(l) = serde_json::from_str::<Only>(text) else {
        return Said::Unreadable;
    };
    let of = Key {
        repo: &l.repo,
        branch: &l.branch,
        scope: &l.scope,
    };
    if ours(of, &l.head, chain, head) {
        Said::Unreadable
    } else {
        Said::Nothing
    }
}
