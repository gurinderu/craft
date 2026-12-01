//! Whether a reply may go to the pull request (realm @nick/craft, node #838): when its head carries
//! commits after the newest one a review was made on, a craft:review run must have read that very
//! head. Whatever stops the check is said, never a refusal: a false refusal stops a lawful reply.

use std::path::Path;

use super::command::Target;

/// The pull request as GitHub has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pr {
    pub url: String,
    /// The commit its head is.
    pub head: String,
    /// The branch it is to merge into, when gh named it.
    pub base: Option<String>,
    /// The commits its reviews and review comments were made on, its author's own reviews (the
    /// replies in its threads among them) left out.
    pub reviewed: Vec<String>,
}

/// What the check asks of the world, apart so its tests need none; `dir` is the command's.
pub trait World {
    /// The PR `target` names; `Ok(None)` when it names no PR.
    fn pr(&self, dir: &Path, target: &Target) -> Result<Option<Pr>, String>;
    /// How many fix commits `head` has after `from`: those `from` does not have, not merges and
    /// not the base branch's `base` (`git rev-list --count --no-merges <from>..<head>
    /// ^origin/<base>`); `Ok(None)` when `from` is not in the checkout.
    fn since(
        &self,
        dir: &Path,
        from: &str,
        head: &str,
        base: Option<&str>,
    ) -> Result<Option<u64>, String>;
    /// Whether the run store holds a finished craft:review run of `head`.
    fn read_head(&self, head: &str) -> Result<bool, String>;
}

/// The check's answer.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// The command names no pull request.
    NotAPr,
    /// No one but its author has reviewed it.
    NoReview,
    /// No commit came after the newest one a review was made on.
    NoFixes,
    /// Fixes came, and a craft:review run read the head.
    Reviewed,
    /// Fixes came after the review made on `reviewed`, and no craft:review run read `head`.
    Refused {
        url: String,
        head: String,
        reviewed: String,
    },
    /// The check could not be made, and why.
    NotChecked(String),
}

impl Decision {
    /// The word the hook log keeps.
    pub fn name(&self) -> &'static str {
        match self {
            Self::NotAPr => "not-a-pr",
            Self::NoReview => "no-review",
            Self::NoFixes => "passed-no-fixes",
            Self::Reviewed => "passed-reviewed",
            Self::Refused { .. } => "refused",
            Self::NotChecked(_) => "not-checked",
        }
    }
}

/// The decision on a publication to `target` from `dir`.
pub fn judge(world: &dyn World, dir: &Path, target: &Target) -> Decision {
    let pr = match world.pr(dir, target) {
        Ok(Some(pr)) => pr,
        Ok(None) => return Decision::NotAPr,
        Err(why) => return Decision::NotChecked(why),
    };
    if pr.reviewed.is_empty() {
        return Decision::NoReview;
    }
    if pr.reviewed.contains(&pr.head) {
        return Decision::NoFixes;
    }
    let (reviewed, after) = match nearest(world, dir, &pr) {
        Ok(found) => found,
        Err(why) => return Decision::NotChecked(why),
    };
    if after == 0 {
        return Decision::NoFixes;
    }
    match world.read_head(&pr.head) {
        Ok(true) => Decision::Reviewed,
        Ok(false) => Decision::Refused {
            url: pr.url,
            head: pr.head,
            reviewed,
        },
        Err(why) => Decision::NotChecked(format!("the run store is not readable ({why})")),
    }
}

/// The reviewed commit the head has the fewest commits after, and how many: the newest review.
fn nearest(world: &dyn World, dir: &Path, pr: &Pr) -> Result<(String, u64), String> {
    let mut best: Option<(String, u64)> = None;
    for from in &pr.reviewed {
        if let Some(n) = world.since(dir, from, &pr.head, pr.base.as_deref())?
            && best.as_ref().is_none_or(|(_, b)| n < *b)
        {
            best = Some((from.clone(), n));
        }
    }
    best.ok_or_else(|| {
        format!(
            "none of the {} commit(s) the PR's reviews were made on is in this checkout",
            pr.reviewed.len()
        )
    })
}

#[cfg(test)]
#[path = "judge_tests.rs"]
pub(super) mod tests;
