//! The cursor over a message: what precedes a document and the comments
//! where one may begin.

use super::{headers, markup::comment_end, next_line, space};

/// The length of the complete comments that open `text`.
fn comments(text: &str) -> usize {
    let mut rest = text;
    while let Some(comment) = rest.trim_start_matches(space).strip_prefix("<!--")
        && let Some(after) = comment_end(comment)
    {
        rest = after;
    }
    text.len() - rest.len()
}

// Positions are offsets into the lowercased message.
pub(super) struct Scan<'a> {
    lower: &'a str,
    start: fn(&str) -> Option<&str>,
    // Where the text not yet kept or removed begins.
    pub(super) from: usize,
    // Where the line under the cursor begins; leading comments belong to
    // the line they open on.
    pub(super) line: usize,
    // The framing of the whole lines from `from` to `fed`.
    body: headers::Body,
    fed: usize,
    // No comment closes past the cursor.
    unclosed: bool,
    // The line is in the model's code block: only a confirmed body opens a page.
    pub(super) fenced: bool,
}

impl<'a> Scan<'a> {
    pub(super) const fn new(lower: &'a str, start: fn(&str) -> Option<&str>) -> Self {
        Self {
            lower,
            start,
            from: 0,
            line: 0,
            body: headers::Body::new(),
            fed: 0,
            unclosed: false,
            fenced: false,
        }
    }

    pub(super) const fn reset(&mut self, from: usize) {
        self.from = from;
        self.line = from;
        self.body = headers::Body::new();
        self.fed = from;
    }

    /// What precedes a document that may begin at `at`.
    pub(super) fn prefix(&mut self, at: usize) -> Option<&'a str> {
        let before = self.lower.split_at(at).0.split_at(self.from).1;
        let start = (!self.fenced).then(|| (self.start)(before)).flatten();
        start.or_else(|| self.in_body().then_some(before))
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

    /// Past the comments where a document may begin: a tag inside one opens
    /// nothing, the opener after them does (realm `@nick/craft`, node #1012).
    pub(super) fn comments(
        &mut self,
        at: usize,
        line: &str,
        opening: fn(&str, &str) -> Option<usize>,
    ) -> Option<usize> {
        let found = line.find("<!--")?;
        let text = self.lower.split_at(at + found).1;
        if self.unclosed
            || opening(line.split_at(found + 1).0, text).is_some()
            || self.prefix(at + found).is_none()
        {
            return None;
        }
        let end = comments(text);
        self.unclosed = end == 0;
        (end > 0).then_some(at + found + end)
    }
}
