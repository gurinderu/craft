//! The end of a delta whose only change since the review is a merge the synthetic base takes out
//! (realm @nick/craft, node #923): nothing of the branch's own to review, said plainly — no
//! wrong-base message, no INCOMPLETE, and never an approval.

use super::{Exit, NOTHING_TO_REVIEW_HELD};
use crate::git::Diff;

/// The exit of `diff` when it was read from a synthetic base and holds no changed file.
pub(super) fn only(diff: &Diff) -> Option<Exit> {
    let a = diff.across.as_ref().filter(|a| !a.synthetic.is_empty())?;
    if !diff.files.is_empty() {
        return None;
    }
    let merge = a.merge.get(..12).unwrap_or(&a.merge);
    Some(Exit {
        verdict: NOTHING_TO_REVIEW_HELD.into(),
        line: format!(
            "⚠️ Warning (NOTHING TO REVIEW) — nothing of the branch's own changed since `{}`: only the merge `{merge}` of `{}`, which the synthetic base takes out. No lens ran because none had anything to look at; not an approval.",
            diff.base, a.parent
        ),
        not_run: None,
        listed: None,
    })
}

#[cfg(test)]
mod tests;
