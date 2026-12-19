//! The cursor over a message: what precedes a document and the comments
//! where one may begin.

mod prefix;

use super::{headers, is_document, markup::comment_end, next_line, space};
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

pub(super) enum Event<'a> {
    Comments(usize),
    Document(usize, &'a str),
}

// Positions are offsets into the lowercased message.
pub(super) struct Scan<'a> {
    lower: &'a str,
    // Where the text not yet kept or removed begins.
    pub(super) from: usize,
    // Where the line under the cursor begins; leading comments belong to
    // the line they open on.
    pub(super) line: usize,
    // The framing of the whole lines from `from` to `fed`.
    body: headers::Body,
    fed: usize,
    prefix: Prefix,
    // No comment closes past the cursor.
    unclosed: bool,
}

impl<'a> Scan<'a> {
    pub(super) const fn new(lower: &'a str) -> Self {
        Self {
            lower,
            from: 0,
            line: 0,
            body: headers::Body::new(),
            fed: 0,
            prefix: Prefix::new(0),
            unclosed: false,
        }
    }

    pub(super) const fn reset(&mut self, from: usize) {
        self.from = from;
        self.line = from;
        self.body = headers::Body::new();
        self.fed = from;
        self.prefix = Prefix::new(from);
    }

    /// What precedes a document that may begin at `at`.
    pub(super) fn prefix(&mut self, at: usize) -> Option<&'a str> {
        let start = self
            .prefix
            .boundary(self.lower, at)
            .or_else(|| self.in_body().then_some(at))?;
        self.lower.get(self.from..start)
    }

    // Text before markup on the first body line belongs to the page, quotes
    // and braces too: no reply follows a confirmed response's framing.
    fn in_body(&mut self) -> bool {
        let mut lines = self.lower.split_at(self.line).0.split_at(self.fed).1;
        while !lines.is_empty() {
            let (line, next) = next_line(lines);
            self.body = self.body.push(line);
            lines = next;
        }
        self.fed = self.line;
        self.body.open()
    }

    /// The first comment run or document opener on `line` whose prefix is
    /// valid: a tag inside a comment opens nothing, the opener after it does
    /// (realm `@nick/craft`, node #1012).
    pub(super) fn line_event(&mut self, at: usize, line: &str) -> Option<Event<'a>> {
        for (pos, _) in line.match_indices('<') {
            let tail = line.split_at(pos).1;
            if tail.starts_with("<!--") {
                if !self.unclosed && self.prefix(at + pos).is_some() {
                    let end = comments(self.lower.split_at(at + pos).1);
                    if end == 0 {
                        self.unclosed = true;
                    } else {
                        return Some(Event::Comments(at + pos + end));
                    }
                }
            } else if is_document(tail)
                && let Some(prefix) = self.prefix(at + pos)
            {
                return Some(Event::Document(pos, prefix));
            }
        }
        None
    }
}
