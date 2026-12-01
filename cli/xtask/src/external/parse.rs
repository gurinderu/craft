//! An external reviewer's findings on a PR, read from its inline review comments and its reviews. The measurement
//! this serves — craft's recall against an external reviewer on the same branch — is realm @nick/craft, node #378.
//! A fork from the craft binary's GraphQL thread reader (`craft pr rejections`), on purpose: that one keeps only
//! threads with a reply and reads a rejection, while a finding here is usually a lone root comment keyed by its REST
//! id, timed by the reviews (bodies, submittedAt, commit) that GraphQL threads do not carry.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;

use super::github::{Comment, PrView};
use super::patterns::Patterns;

/// The hidden line that marks a comment as craft's finding, as the craft binary posts it
/// (cli/crates/craft-review/src/publish/body.rs).
pub const FINDING_COMMENT_MARKER: &str = "<!-- craft-finding -->";

#[derive(Debug, Clone, PartialEq)]
pub struct Round {
    pub at: String,
    pub head: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub id: String,
    pub path: Option<String>,
    pub line: Option<f64>,
    pub sev: Option<String>,
    pub tier: Option<String>,
    pub body: String,
    pub ctx: String,
    pub url: Option<String>,
    pub root_id: Option<f64>,
    pub round: Round,
    pub rounds: u32,
}

/// How the findings are read: whose posts, which ids, which dropped, which severity words.
pub struct Options<'a> {
    pub reviewers: &'a [String],
    pub id_re: Option<&'a Regex>,
    pub ex_re: Option<&'a Regex>,
    pub sev_re: &'a Regex,
    pub marked: bool,
    pub aside_pre_existing: bool,
}

/// What a reviewer's status reply says: its status (lower-cased), the commit it names, when it was posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: String,
    pub sha: String,
    pub at: String,
}

/// A comment craft's review engine posted: never the external reviewer's.
pub fn is_craft(body: &str) -> bool {
    body.contains(FINDING_COMMENT_MARKER)
}

/// Whose posts count: under fluence-review's format only those carrying its marks.
pub(super) fn by_reviewer(
    p: &Patterns,
    login: &str,
    body: &str,
    reviewers: &[String],
    marked: bool,
) -> bool {
    reviewers.iter().any(|r| r == login) && !is_craft(body) && (!marked || p.is_fluence(body))
}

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

/// The external reviewer: the accounts that posted fluence-review's marks, whoever they are — the PR author's
/// included, `marked` true; with no such mark, [`default_reviewers`], `marked` false.
pub fn detect_reviewer(p: &Patterns, pr: &PrView, comments: &[Comment]) -> (Vec<String>, bool) {
    let marked = unique(
        posts(pr, comments)
            .filter(|(_, b)| p.is_fluence(b))
            .map(|(l, _)| l.to_owned()),
    );
    if marked.is_empty() {
        (default_reviewers(p, pr, comments), false)
    } else {
        (marked, true)
    }
}

/// Whether any of the reviewers posted fluence-review's marks.
pub fn posts_marks(p: &Patterns, pr: &PrView, comments: &[Comment], reviewers: &[String]) -> bool {
    posts(pr, comments).any(|(l, b)| reviewers.iter().any(|r| r == l) && p.is_fluence(b))
}

/// Root comment id → the reviewer's status replies on that thread, in the order they were posted.
pub fn status_replies(
    p: &Patterns,
    comments: &[Comment],
    reviewers: &[String],
    marked: bool,
) -> BTreeMap<u64, Vec<Reply>> {
    let mut out: BTreeMap<u64, Vec<Reply>> = BTreeMap::new();
    for c in comments {
        let Some(root) = c.in_reply_to else { continue };
        if !by_reviewer(p, &c.login, &c.body, reviewers, marked) {
            continue;
        }
        if let Some((status, sha)) = p.reply_status(&c.body) {
            out.entry(root.to_bits()).or_default().push(Reply {
                status,
                sha,
                at: c.created_at.clone(),
            });
        }
    }
    out
}

mod findings;

#[cfg(test)]
pub use findings::Parsed;
pub use findings::parse_findings;

#[cfg(test)]
mod tests;
