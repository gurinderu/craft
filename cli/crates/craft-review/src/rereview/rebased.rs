//! What a round whose chain was carried over a rebase says of it, and where it ends when nothing
//! came after the rebase (realm @nick/craft, node #1059).

use crate::chain::Rebased;
use crate::coverage::{Exit, NOTHING_TO_REVIEW_HELD};
use crate::prompts::ReScope;
use crate::state::RunState;

fn short(commit: &str) -> String {
    crate::plain::line(commit).chars().take(12).collect()
}

/// The exit of a `run` with nothing but the rebase since the round it builds on: no lens has
/// anything to read, that round's open findings are judged again, and with none of them left it is
/// a Warning, never that round's verdict.
pub(crate) fn exit(run: &RunState) -> Option<Exit> {
    let prior = run.chain.prior.as_ref()?;
    let rebased = prior.rebased.as_ref()?;
    if run.context.re_review != ReScope::Fixes || !run.diff.files.is_empty() {
        return None;
    }
    Some(Exit {
        verdict: NOTHING_TO_REVIEW_HELD.into(),
        line: format!(
            "⚠️ Warning (NOTHING TO REVIEW) — nothing this run reviews changed since round {} but by a rebase: the branch's commits up to `{}` make the very patches that round read up to `{}`. No lens ran and no gate was run; the open findings were judged again. Not an approval: nothing read what the new base changed around them.",
            prior.round,
            short(&rebased.to),
            short(&rebased.from),
        ),
        not_run: None,
        listed: None,
    })
}

/// Whether `run` was to know the project's records: not one with nothing but a rebase since the
/// round it builds on, which recalls none, unless it was given its own.
pub(crate) fn recalled(run: &RunState) -> bool {
    run.memory.passed.is_some() || exit(run).is_none()
}

/// What the report's round line adds for a chain carried over `rebased` from round `round`.
pub(crate) fn said(rebased: &Rebased, round: u32, scope: ReScope) -> String {
    let unread = if scope == ReScope::Fixes {
        format!(
            "; no lens read what the new base `{}` changed around them",
            short(&rebased.onto)
        )
    } else {
        String::new()
    };
    format!(
        "; the chain was carried over a rebase from `{}`: the branch's first commits, up to `{}`, make the very patches round {round} read{unread}",
        short(&rebased.from),
        short(&rebased.to),
    )
}
