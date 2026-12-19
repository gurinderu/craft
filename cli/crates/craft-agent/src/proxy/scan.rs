//! The cursor over a message: what precedes a document and the comments
//! where one may begin.

mod prefix;

use super::{markup::comment_end, space};
#[cfg(test)]
pub(super) use prefix::Prefix;
#[cfg(not(test))]
use prefix::Prefix;

/// The length of the complete comments that open `text`.
pub(super) fn comments(text: &str) -> usize {
    let mut rest = text;
    while let Some(comment) = rest.trim_start_matches(space).strip_prefix("<!--")
        && let Some(after) = comment_end(comment)
    {
        rest = after;
    }
    text.len() - rest.len()
}

fn next_closer_end(text: &str, from: usize) -> Option<usize> {
    let tail = text.get(from..)?;
    tail.match_indices('-').find_map(|(at, _)| {
        let rest = tail.split_at(at).1;
        let len = if rest.starts_with("-->") {
            3
        } else if rest.starts_with("--!>") {
            4
        } else {
            return None;
        };
        Some(from + at + len)
    })
}

pub(super) fn last_closer(text: &str) -> Option<usize> {
    text.rmatch_indices('-').find_map(|(at, _)| {
        let rest = text.split_at(at).1;
        (rest.starts_with("-->") || rest.starts_with("--!>")).then_some(at)
    })
}

/// The length of leading complete HTML comments, including any standalone
/// `<!--!>` / `<!---!>` comment that an outer comment stopped on.
pub(super) fn opening_comments(lower: &str) -> usize {
    let mut at = comments(lower);
    let mut prefix = Prefix::new(0);
    prefix.advance(lower, at);
    while prefix.is_open() {
        let Some(end) = next_closer_end(lower, at) else {
            break;
        };
        at = end + comments(lower.split_at(end).1);
        prefix.advance(lower, at);
    }
    at
}

// Positions are offsets into the lowercased message.
pub(super) struct Scan<'a> {
    lower: &'a str,
    last_closer: Option<usize>,
    // Where the text not yet kept or removed begins.
    pub(super) from: usize,
    prefix: Prefix,
}

impl<'a> Scan<'a> {
    pub(super) fn new(lower: &'a str) -> Self {
        Self {
            lower,
            last_closer: last_closer(lower),
            from: 0,
            prefix: Prefix::new(0),
        }
    }

    pub(super) const fn reset(&mut self, from: usize) {
        self.from = from;
        self.prefix = Prefix::new(from);
    }

    /// What precedes a document that may begin at `at`.
    pub(super) fn prefix(&mut self, at: usize) -> Option<&'a str> {
        let start = self.prefix.boundary(self.lower, at, self.last_closer)?;
        self.lower.get(self.from..start)
    }
}
