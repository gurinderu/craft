//! What a round nothing changed before says: the verdict it takes over and where that verdict's own
//! run stands (realm @nick/craft, node #1054).

use std::path::Path;

use super::Unchanged;
use crate::coverage::Exit;
use crate::rereview::Chain;

/// The exit of a run `chain` found unchanged since its prior round: that round's verdict, which the
/// report caps when it is an Approve (`report/reduced_cap.rs`).
#[must_use]
pub fn exit(chain: &Chain) -> Option<Exit> {
    let u = chain.unchanged.as_ref()?;
    let head = crate::plain::line(&u.head)
        .chars()
        .take(12)
        .collect::<String>();
    let (n, v) = (u.round, crate::plain::line(&u.verdict));
    let open = chain.priors.iter().any(|p| p.row.disposition == "open");
    let open = if open {
        ", and its open findings stay open as it left them"
    } else {
        ""
    };
    Some(Exit {
        verdict: u.verdict.clone(),
        line: format!(
            "{v} — NOTHING CHANGED since round {n} (head `{head}`): HEAD is that commit and the branch's rounds covered what this run asks, so no lens ran; round {n}'s verdict was {v}{open}{}. Records added to the project's memory since round {n}, or withdrawn from it, make no difference here. `fresh` reads the whole diff again in a new chain, `fullEvery=1` in this one",
            held_by(chain, u)
        ),
        not_run: None,
        listed: None,
    })
}

/// Where the inherited verdict's own run says what it did and did not do, its degraded notes among
/// them, and the coverage gaps it named, which may be what held it short of Approve.
pub(super) fn held_by(chain: &Chain, u: &Unchanged) -> String {
    let gaps = if u.gaps.is_empty() {
        String::new()
    } else {
        format!("; it named: {}", crate::plain::line(&u.gaps.join("; ")))
    };
    let dir = chain.prior.as_ref().map(|p| p.dir.as_str());
    let report = Path::new(dir.unwrap_or_default()).join("report.md");
    let report = crate::plain::line(&report.display().to_string());
    format!("{gaps}; its report is `{report}`")
}

/// Why a run found unchanged has nothing of its own to post: the run whose findings are published
/// instead. `None` for any other run.
pub(crate) fn not_posted(chain: &Chain) -> Option<String> {
    let u = chain.unchanged.as_ref()?;
    let dir = chain.prior.as_ref().map(|p| p.dir.as_str());
    Some(format!(
        "nothing was posted: nothing changed since round {0}, so this run found nothing of its own; round {0}'s findings, if they are not on the PR yet, are published with `craft review comment --run {1}`",
        u.round,
        dir.unwrap_or_default()
    ))
}
