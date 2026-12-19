//! Linear-time standalone and leading-comment prefix tracker for [`super::Scan`].

use super::super::{headers, space, status};

fn earlier(a: Option<usize>, b: Option<usize>) -> Option<usize> {
    a.into_iter().chain(b).min()
}

fn abrupt_end(body: &str) -> Option<usize> {
    body.starts_with('>')
        .then_some(5)
        .or_else(|| body.starts_with("->").then_some(6))
}

fn bang_prefix(body: &str) -> Option<usize> {
    body.starts_with("!>")
        .then_some(6)
        .or_else(|| body.starts_with("-!>").then_some(7))
}

// Tracks whether the current line's slice up to the cursor is standalone
// (empty, a bare 3-digit status with optional `:`, or an HTTP status line
// without `{` or `"`) in O(1) without rescanning back to the line start.
#[derive(Clone, Copy)]
struct Line {
    first: Option<usize>,
    last: usize,
    first_ws: Option<usize>,
    code: Option<usize>,
    quoted: bool,
}

const EMPTY_LINE: Line = Line {
    first: None,
    last: 0,
    first_ws: None,
    code: None,
    quoted: false,
};

impl Line {
    fn push_token(&mut self, start: usize, end: usize) {
        self.first.get_or_insert(start);
        if self.first_ws.is_some() {
            self.code.get_or_insert(start);
        }
        self.last = end;
    }

    fn push_char(&mut self, at: usize, ch: char) {
        if space(ch) {
            if ch.is_whitespace() && self.first.is_some() {
                self.first_ws.get_or_insert(at);
            } else if !ch.is_whitespace() && self.first_ws.is_some() {
                self.code.get_or_insert(at);
            }
            return;
        }
        if matches!(ch, '{' | '"') {
            self.quoted = true;
        }
        self.push_token(at, at + ch.len_utf8());
    }

    fn standalone(self, lower: &str) -> bool {
        let Some(first) = self.first else {
            return true;
        };
        let prefix = lower.get(first..self.last).unwrap_or_default();
        if prefix.strip_suffix(':').unwrap_or(prefix).len() == 3 && status(prefix) {
            return true;
        }
        !self.quoted
            && self.first_ws.zip(self.code).is_some_and(|(ws, code)| {
                let head = lower.get(first..ws).unwrap_or_default();
                let rest = lower.get(code..self.last).unwrap_or_default();
                (head == "http" || head.starts_with("http/")) && status(rest)
            })
    }
}

pub(in crate::proxy) struct Prefix {
    cursor: usize,
    line_start: usize,
    open: Option<usize>,
    chain: Option<usize>,
    line: Line,
    body: headers::Body,
}

impl Prefix {
    pub(in crate::proxy) const fn new(from: usize) -> Self {
        Self {
            cursor: from,
            line_start: from,
            open: None,
            chain: None,
            line: EMPTY_LINE,
            body: headers::Body::new(),
        }
    }

    pub(super) const fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The earliest valid prefix in `from..to` whose remainder up to `to` is
    /// complete HTML comments, or `to` itself if `from..to` is standalone or
    /// opens a confirmed response body. Returns `None` when `to` sits inside
    /// an open comment that closes at or after `to`.
    ///
    /// Callers must pass monotonically non-decreasing byte offsets `to` that do
    /// not split a comment delimiter or `\r\n` (such as `<` or end-of-buffer).
    pub(in crate::proxy) fn boundary(
        &mut self,
        lower: &str,
        to: usize,
        last_closer: Option<usize>,
    ) -> Option<usize> {
        self.advance(lower, to);
        if let Some(chain) = self.chain {
            return Some(chain);
        }
        if self.open.is_some() && last_closer.is_some_and(|c| c >= to) {
            return None;
        }
        self.valid_start(lower).then_some(to)
    }

    pub(super) fn advance(&mut self, lower: &str, to: usize) {
        while let Some(rest) = lower.get(self.cursor..to)
            && let Some(ch) = rest.chars().next()
        {
            if let Some(body) = rest.strip_prefix("<!--") {
                self.open_comment(lower, body);
            } else if rest.starts_with("-->") {
                self.close_comment(3);
            } else if rest.starts_with("--!>") {
                self.close_comment(4);
            } else if matches!(ch, '\r' | '\n') {
                let len = if rest.starts_with("\r\n") { 2 } else { 1 };
                let finished = lower.get(self.line_start..self.cursor).unwrap_or_default();
                self.body = self.body.push(finished);
                self.line = EMPTY_LINE;
                self.cursor += len;
                self.line_start = self.cursor;
            } else {
                if !space(ch) {
                    self.chain = None;
                }
                self.line.push_char(self.cursor, ch);
                self.cursor += ch.len_utf8();
            }
        }
    }

    fn valid_start(&self, lower: &str) -> bool {
        self.line.standalone(lower) || self.body.open()
    }

    fn open_comment(&mut self, lower: &str, body: &str) {
        let start = self.cursor;
        let eff = self
            .chain
            .or_else(|| self.valid_start(lower).then_some(start));
        let len = if let Some(len) = abrupt_end(body) {
            self.chain = earlier(self.open, eff);
            self.open = None;
            len
        } else if let Some(len) = bang_prefix(body) {
            self.chain = self.open;
            self.open = eff;
            len
        } else {
            self.open = earlier(self.open, eff);
            self.chain = None;
            4
        };
        self.line.push_token(start, start + len);
        self.cursor = start + len;
    }

    fn close_comment(&mut self, len: usize) {
        let start = self.cursor;
        self.chain = self.open;
        self.open = None;
        self.line.push_token(start, start + len);
        self.cursor = start + len;
    }
}
