//! An external reviewer's findings on a PR, read from its inline review comments and its reviews. The measurement
//! this serves — craft's recall against an external reviewer on the same branch — is realm @nick/craft, node #378.
//! A fork from the craft binary's GraphQL thread reader (`craft pr rejections`), on purpose: that one keeps only
//! threads with a reply and reads a rejection, while a finding here is usually a lone root comment keyed by its REST
//! id, timed by the reviews (bodies, submittedAt, commit) that GraphQL threads do not carry.

use std::collections::BTreeMap;

use regex::Regex;

use super::github::Comment;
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
    /// The reviewers who post in fluence-review's format: only their posts carrying its marks count, read with
    /// `marked_sev_re`; every other reviewer's posts count, read with `sev_re`.
    pub marked: &'a [String],
    pub id_re: Option<&'a Regex>,
    pub ex_re: Option<&'a Regex>,
    pub sev_re: &'a Regex,
    pub marked_sev_re: &'a Regex,
    pub aside_pre_existing: bool,
}

impl Options<'_> {
    /// The severity words of `login`'s posts.
    pub fn sev_for(&self, login: &str) -> &Regex {
        if self.marked.iter().any(|m| m == login) {
            self.marked_sev_re
        } else {
            self.sev_re
        }
    }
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

/// Whose posts count: a reviewer's, and of a reviewer in fluence-review's format (`marked`) only those carrying its
/// marks.
pub(super) fn by_reviewer(
    p: &Patterns,
    login: &str,
    body: &str,
    reviewers: &[String],
    marked: &[String],
) -> bool {
    reviewers.iter().any(|r| r == login)
        && !is_craft(body)
        && (!marked.iter().any(|m| m == login) || p.is_fluence(body))
}

/// Root comment id → the reviewer's status replies on that thread, in the order they were posted.
pub fn status_replies(
    p: &Patterns,
    comments: &[Comment],
    reviewers: &[String],
    marked: &[String],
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
mod join;
mod reviewers;

#[cfg(test)]
pub use findings::Parsed;
pub use findings::parse_findings;
#[cfg(test)]
pub use reviewers::default_reviewers;
pub use reviewers::{detect_reviewer, marked_among};

#[cfg(test)]
mod tests;
