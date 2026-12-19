//! The cursor over a message: what precedes a document and the comments
//! where one may begin.

mod prefix;

use super::{markup::comment_end, space};
#[cfg(test)]
pub(super) use prefix::Prefix;
#[cfg(not(test))]
use prefix::Prefix;
pub(super) use prefix::comment_state;

/// The length of the complete comments that open `text`.
#[cfg(test)]
pub(super) fn comments(text: &str) -> usize {
    let mut rest = text;
    while let Some(comment) = rest.trim_start_matches(space).strip_prefix("<!--")
        && let Some(after) = comment_end(comment)
    {
        rest = after;
    }
    text.len() - rest.len()
}

fn one_comment(text: &str) -> Option<usize> {
    let comment = text.trim_start_matches(space).strip_prefix("<!--")?;
    let after = comment_end(comment)?;
    Some(text.len() - after.len())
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

/// Checks `opens` at the start and after each leading complete comment,
/// including speculative inner `<!--!>` / `<!---!>` comment closures, stopping
/// as soon as `opens` fires so a later closer inside the page cannot skip it.
pub(super) fn opens_past_comments(lower: &str, opens: impl Fn(&str, usize) -> bool) -> bool {
    let last = last_closer(lower);
    let mut prefix = Prefix::new(0);
    let mut at = 0;
    loop {
        if opens(lower, at) {
            return true;
        }
        let next = if prefix.is_open() {
            next_closer_end(lower, at)
        } else {
            one_comment(lower.split_at(at).1).map(|len| at + len)
        };
        let Some(end) = next else {
            return false;
        };
        at = end;
        prefix.advance(lower, at, last);
    }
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
