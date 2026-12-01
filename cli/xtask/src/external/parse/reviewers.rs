//! Who the external reviewer is: named by `--reviewer`, or found by fluence-review's marks or as the one other
//! commenter — never the PR author, never a guess between candidates.

use std::collections::BTreeSet;

use super::is_craft;
use crate::external::github::{Comment, PrView};
use crate::external::patterns::Patterns;

/// Everything posted on the PR, as login and body.
fn posts<'a>(pr: &'a PrView, comments: &'a [Comment]) -> impl Iterator<Item = (&'a str, &'a str)> {
    let c = comments.iter().map(|c| (c.login.as_str(), c.body.as_str()));
    c.chain(
        pr.reviews
            .iter()
            .map(|r| (r.login.as_str(), r.body.as_str())),
    )
}

/// `[...new Set(items)]`: the first of each, in order.
fn unique(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    items.filter(|i| seen.insert(i.clone())).collect()
}

/// Everyone who commented or reviewed, except the PR author, CI bots and craft's own comments.
pub fn default_reviewers(p: &Patterns, pr: &PrView, comments: &[Comment]) -> Vec<String> {
    let logins = posts(pr, comments)
        .filter(|(_, body)| !is_craft(body))
        .map(|(l, _)| l.to_owned());
    unique(logins)
        .into_iter()
        .filter(|l| pr.author.as_deref() != Some(l) && !p.bot.is_match(l))
        .collect()
}

/// The accounts that posted fluence-review's marks, whoever they are, in the order they first did.
fn marking(p: &Patterns, pr: &PrView, comments: &[Comment]) -> Vec<String> {
    unique(
        posts(pr, comments)
            .filter(|(_, b)| p.is_fluence(b))
            .map(|(l, _)| l.to_owned()),
    )
}

/// The external reviewer when `--reviewer` names none, and whether it posts in fluence-review's format: the one
/// account other than the PR author that posted fluence-review's marks; with no such mark, the one commenter
/// [`default_reviewers`] finds, or none. Never the PR author, whose own notes would read as findings: marks only from
/// the author's account, or more than one candidate, is refused with why, naming them, for `--reviewer` to choose.
pub fn detect_reviewer(
    p: &Patterns,
    pr: &PrView,
    comments: &[Comment],
) -> Result<(Vec<String>, bool), String> {
    let pass = "pass --reviewer <login>";
    let marked = marking(p, pr, comments);
    let others: Vec<String> = marked
        .iter()
        .filter(|l| pr.author.as_deref() != Some(l.as_str()))
        .cloned()
        .collect();
    match (marked.is_empty(), others.as_slice()) {
        (false, [one]) => Ok((vec![one.clone()], true)),
        (false, []) => Err(format!(
            "fluence-review marks posted only by the PR author {}: pass --reviewer {0} to measure them",
            marked.join(",")
        )),
        (false, many) => Err(format!(
            "fluence-review marks posted by more than one account: {}; {pass}",
            many.join(", ")
        )),
        (true, _) => match default_reviewers(p, pr, comments) {
            many if many.len() > 1 => Err(format!(
                "more than one account commented: {}; {pass}",
                many.join(", ")
            )),
            one => Ok((one, false)),
        },
    }
}

/// The reviewers among `reviewers` that posted fluence-review's marks: each read in its format, the rest generic.
pub fn marked_among(
    p: &Patterns,
    pr: &PrView,
    comments: &[Comment],
    reviewers: &[String],
) -> Vec<String> {
    let marking = marking(p, pr, comments);
    reviewers
        .iter()
        .filter(|r| marking.contains(r))
        .cloned()
        .collect()
}
