//! The framing before a confirmed document (nodes #1010, #1026).

use std::ops::Range;

use super::{http_status, next_line, space, status};

fn field(line: &str) -> Option<&str> {
    let (key, _) = line.split_once(':')?;
    (!key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)))
    .then_some(key)
}

fn http_warning(value: &str) -> bool {
    let Some((prefix, text)) = value.split_once('"') else {
        return false;
    };
    let mut words = prefix.split_ascii_whitespace();
    words
        .next()
        .is_some_and(|code| code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()))
        && words.next().is_some()
        && words.next().is_none()
        && prefix.ends_with([' ', '\t'])
        && text.contains('"')
}

fn diagnostic(line: &str) -> bool {
    line.split_once(':').is_some_and(|(key, value)| {
        key.eq_ignore_ascii_case("error")
            || (key.eq_ignore_ascii_case("warning") && !http_warning(value))
    })
}

// A bare status can frame a page across blank lines, but may only
// confirm fields immediately adjacent to it.
#[derive(Clone, Copy)]
pub(super) enum Headers {
    Empty,
    Bare(usize),
    Separated(usize),
    Http(usize),
    Fields(usize),
    Confirmed(usize),
}

impl Headers {
    fn new_status(&self, line: &str) -> bool {
        status(line) && !(matches!(self, Self::Confirmed(_)) && field(line).is_some())
    }

    fn push(self, line: &str, at: usize) -> Self {
        let http = http_status(line);
        if http || self.new_status(line) {
            if line.contains('<') {
                return Self::Empty;
            }
            return if http { Self::Http(at) } else { Self::Bare(at) };
        }
        let (start, key) = match (self, field(line)) {
            (Self::Bare(start) | Self::Separated(start), None) if line.is_empty() => {
                return Self::Separated(start);
            }
            // Inside a confirmed block keep the start even across diagnostics:
            // keep_before copies just those lines back out.
            (confirmed @ Self::Confirmed(_), Some(_)) => return confirmed,
            (_, None) => return Self::Empty,
            (_, Some(_)) if diagnostic(line) => return Self::Empty,
            (Self::Bare(start) | Self::Http(start), Some(_)) => return Self::Confirmed(start),
            (Self::Fields(start), Some(key)) => (start, key),
            (Self::Empty | Self::Separated(_), Some(key)) => (at, key),
        };
        match key {
            "content-type" | "content-length" | "set-cookie" | "retry-after" | "warning" => {
                Self::Confirmed(start)
            }
            _ => Self::Fields(start),
        }
    }
}

/// Whole lines read so far; their framing opens a body at a blank line.
#[derive(Clone, Copy)]
pub(super) enum Body {
    Head(Headers),
    // Only blank lines since the separator.
    Open,
    Past,
}

impl Body {
    pub(super) const fn new() -> Self {
        Self::Head(Headers::Empty)
    }

    pub(super) fn push(self, line: &str) -> Self {
        let line = line.trim_matches(space);
        match self {
            Self::Head(Headers::Http(_) | Headers::Confirmed(_)) | Self::Open
                if line.is_empty() =>
            {
                Self::Open
            }
            Self::Head(headers) => Self::Head(headers.push(line, 0)),
            Self::Open | Self::Past => Self::Past,
        }
    }

    /// The next line is the first of a confirmed response's body.
    pub(super) const fn open(self) -> bool {
        matches!(self, Self::Open)
    }
}

fn header_lines(before: &str) -> Range<usize> {
    let mut headers = Headers::Empty;
    let mut rest = before;
    while rest.contains(['\r', '\n']) {
        let (line, next) = next_line(rest);
        let line = line.trim_matches(space);
        // Once the body opens even a status on the opener's line is body text.
        if let Headers::Http(start) | Headers::Confirmed(start) = headers
            && line.is_empty()
        {
            return start..before.len() - rest.len();
        }
        headers = headers.push(line, before.len() - rest.len());
        rest = next;
    }
    let prefix = rest.trim_matches(space);
    let end = before.len() - rest.len();
    let start = match headers {
        Headers::Http(start) | Headers::Confirmed(start) => {
            (!headers.new_status(prefix) && !http_status(prefix)).then_some(start)
        }
        Headers::Bare(start) | Headers::Separated(start) => prefix.is_empty().then_some(start),
        Headers::Empty | Headers::Fields(_) => None,
    }
    .unwrap_or(end);
    start..end
}

// Keep interleaved diagnostics verbatim, but never read labels out of the body.
pub(super) fn keep_before(safe: &mut String, original: &str, before: &str) {
    let block = header_lines(before);
    let (prefix, mut rest) = original.split_at(block.end).0.split_at(block.start);
    safe.push_str(prefix);
    while !rest.is_empty() {
        let (line, next) = next_line(rest);
        if diagnostic(line.trim_matches(space)) {
            safe.push_str(rest.split_at(rest.len() - next.len()).0);
        }
        rest = next;
    }
}
