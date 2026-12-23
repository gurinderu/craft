//! A reduced round caps the verdict at Warning, never Approve: a delta round reviews only the fix
//! commits, and a light pass skips the whole-diff lenses and the verification of Lows, so neither
//! has read enough to call the change clean. Approve comes only from a full round; findings still
//! raise the verdict as ever. Nor does a round with nothing changed since its prior, which read
//! nothing at all: it gives the prior's verdict, an Approve as a Warning (realm @nick/craft, node
//! #1054).

use crate::coverage::Exit;
use crate::state::RunState;

/// What makes `state` a reduced round, as its verdict line names it; `None` for a full round.
fn reduced(state: &RunState) -> Option<&'static str> {
    if state.chain.unchanged.is_some() {
        Some("this run read nothing")
    } else if state.context.re_review.is_delta(state.delta) {
        Some("a delta round that reviewed only the fix commits")
    } else if state.chain.lightened {
        Some("the branch's periodic re-read (fullEvery), run light,")
    } else if state.light {
        Some("a light round (depth=light)")
    } else {
        None
    }
}

/// `worst` with a reduced round's cap: an Approve becomes a Warning, any other verdict stands.
pub(super) fn cap<'a>(state: &RunState, worst: &'a str) -> &'a str {
    if worst == "Approve" && reduced(state).is_some() {
        "Warning"
    } else {
        worst
    }
}

/// Whether a reduced round overrides `exit`'s own Approve (nothing reviewable in the change, or the
/// prior round's): a delta over docs alone still says nothing of the earlier rounds' concerns.
pub(super) fn over_exit(state: &RunState, exit: &Exit) -> bool {
    reduced(state).is_some() && exit.verdict.starts_with("Approve")
}

/// Why a reduced round holds the verdict, when it turned `uncapped` (the verdict before the cap,
/// the gate's applied) from Approve into a Warning; `None` otherwise, and when something did not
/// run: INCOMPLETE then names the cause, not the cap.
pub(super) fn reason(state: &RunState, uncapped: &str) -> Option<String> {
    let exit_approves = state.exit.as_ref().is_none_or(|e| over_exit(state, e));
    let holds = uncapped == "Approve" && exit_approves && state.not_run.is_empty();
    let what = reduced(state).filter(|_| holds)?;
    if state.chain.unchanged.is_some() {
        return Some(format!(
            "{what}, so it gives at most Warning, never Approve"
        ));
    }
    let how = if state.chain.lightened {
        format!("for a {}", super::light::PERIODIC_FULL)
    } else {
        "Approve comes only from a full round (the whole diff, `depth=full`)".to_owned()
    };
    Some(format!("{what} never approves: {how}"))
}
