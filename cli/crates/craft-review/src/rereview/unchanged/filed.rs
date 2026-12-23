//! Whether another round of this branch filed its outcome on the very commit a round read since that
//! round started, whatever part of the branch either was asked for: what one found may lie in what
//! the other read. The newest round is the one started last, so one begun before it and finished
//! after it, or stopped and resumed since, may hold findings it never saw (realm @nick/craft, node
//! #1054).

use std::path::Path;

use serde::Deserialize;

use super::beside::{self, Said};
use crate::chain::{read_record, record_path};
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
                let ours = ours((&r.repo, &r.branch, &r.head), chain, &prior.head);
                if ours && r.finished_at_ms >= started {
                    Said::Ended("filed its outcome")
                } else {
                    Said::Nothing
                }
            },
        )
    };
    beside::find(prior, said, |said, at| match said {
        Said::Nothing => None,
        Said::Ended(how) => Some(format!(
            "another round of the branch {how} on this very commit since round {n} started (run {at})"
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
    head: String,
}

/// Whether the round of (`repo`, `branch`) on `head` is one of `chain`'s branch on the commit `at`.
fn ours((repo, branch, head): (&str, &str, &str), chain: &Chain, at: &str) -> bool {
    head == at && repo == chain.repo && chain.branch.as_deref() == Some(branch)
}

/// What the link `text`, none this craft reads, says of a round of `chain`'s branch on `head`.
fn told(text: &str, chain: &Chain, head: &str) -> Said {
    if let Some(said) = beside::unnamed(text, head) {
        return said;
    }
    let Ok(l) = serde_json::from_str::<Only>(text) else {
        return Said::Unreadable;
    };
    if ours((&l.repo, &l.branch, &l.head), chain, head) {
        Said::Unreadable
    } else {
        Said::Nothing
    }
}
