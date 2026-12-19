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

/// Advances raw HTML5 lexical comment state across `rest`.
pub(in crate::proxy) fn comment_state(mut rest: &str, mut in_comment: bool) -> bool {
    while let Some(ch) = rest.chars().next() {
        if let Some(body) = rest.strip_prefix("<!--") {
            let len = if let Some(len) = abrupt_end(body) {
                in_comment = false;
                len
            } else if let Some(len) = bang_prefix(body) {
                in_comment = !in_comment;
                len
            } else {
                in_comment = true;
                4
            };
            rest = rest.split_at(len).1;
        } else if rest.starts_with("-->") {
            in_comment = false;
            rest = rest.split_at(3).1;
        } else if rest.starts_with("--!>") {
            in_comment = false;
            rest = rest.split_at(4).1;
        } else {
            rest = rest.split_at(ch.len_utf8()).1;
        }
    }
    in_comment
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
    // Raw HTML5 lexical comment state (true inside any `<!--`, prose-prefixed
    // or standalone) so commented-out headers and inner `<!--!>` are classified
    // by the real HTML5 comment boundary.
    in_comment: bool,
    // Whether the current line started inside a closed HTML5 comment.
    line_in_comment: bool,
    // Forward HTML5 comment currently open from a valid start (shields markup).
    real_open: Option<usize>,
    // Inner `<!--!>` / `<!---!>` comment that closed an outer `in_comment`:
    // recovers a standalone comment chain when closed, without shielding
    // subsequent standalone markup or headers.
    spec_open: Option<usize>,
    chain: Option<usize>,
    line: Line,
    body: headers::Body,
}

impl Prefix {
    pub(in crate::proxy) const fn new(from: usize) -> Self {
        Self {
            cursor: from,
            line_start: from,
            in_comment: false,
            line_in_comment: false,
            real_open: None,
            spec_open: None,
            chain: None,
            line: EMPTY_LINE,
            body: headers::Body::new(),
        }
    }

    pub(super) const fn is_open(&self) -> bool {
        self.real_open.is_some() || self.spec_open.is_some()
    }

    /// The earliest valid prefix in `from..to` whose remainder up to `to` is
    /// complete HTML comments (`self.chain`, which takes precedence), or `to`
    /// itself if `from..to` is standalone or opens a confirmed response body.
    /// When no complete comment chain ends at `to`, returns `None` if `to`
    /// sits inside an open forward HTML5 comment started at a valid boundary
    /// (`real_open`) that closes at or after `to`; prose-prefixed comments and
    /// speculative inner `<!--!>` / `<!---!>` comments do not shield `to`.
    ///
    /// Callers must pass monotonically non-decreasing byte offsets `to` that do
    /// not split a comment delimiter or `\r\n` (such as `<` or end-of-buffer).
    pub(in crate::proxy) fn boundary(
        &mut self,
        lower: &str,
        to: usize,
        last_closer: Option<usize>,
    ) -> Option<usize> {
        self.advance(lower, to, last_closer);
        if let Some(chain) = self.chain {
            return Some(chain);
        }
        if self.real_open.is_some() && last_closer.is_some_and(|c| c >= to) {
            return None;
        }
        self.valid_start(lower).then_some(to)
    }

    pub(super) fn advance(&mut self, lower: &str, to: usize, last_closer: Option<usize>) {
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
                let closed_ahead = last_closer.is_some_and(|c| c >= self.cursor);
                let line_commented = self.line_in_comment || (self.in_comment && closed_ahead);
                let finished = if line_commented {
                    "<!--"
                } else {
                    lower.get(self.line_start..self.cursor).unwrap_or_default()
                };
                self.body = self.body.push(finished);
                self.line = EMPTY_LINE;
                self.cursor += len;
                self.line_start = self.cursor;
                self.line_in_comment =
                    self.in_comment && last_closer.is_some_and(|c| c >= self.cursor);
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
            self.chain = earlier(earlier(self.real_open, self.spec_open), eff);
            self.real_open = None;
            self.spec_open = None;
            self.in_comment = false;
            len
        } else if let Some(len) = bang_prefix(body) {
            if self.in_comment {
                self.chain = earlier(self.real_open, self.spec_open);
                self.real_open = None;
                self.spec_open = eff;
                self.in_comment = false;
            } else {
                self.chain = self.spec_open;
                self.real_open = eff;
                self.spec_open = None;
                self.in_comment = true;
            }
            len
        } else {
            self.real_open = earlier(self.real_open, eff);
            self.chain = None;
            self.in_comment = true;
            4
        };
        self.line.push_token(start, start + len);
        self.cursor = start + len;
    }

    fn close_comment(&mut self, len: usize) {
        let start = self.cursor;
        self.chain = earlier(self.real_open, self.spec_open);
        self.real_open = None;
        self.spec_open = None;
        self.in_comment = false;
        self.line.push_token(start, start + len);
        self.cursor = start + len;
    }
}
