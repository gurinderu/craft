//! Incremental column-0 detector for unauthenticated `agy` login prompts.
//! Scans each stderr byte once in O(N) total time while suppressing matches
//! inside open proxy markup or multiline approval calls.

use super::reply::{question_target, status_reason};

const LOGIN_REQUIRED: &str = "authentication required; run 'agy login' to sign in";

fn starts_with_ascii_ci(text: &str, prefix: &str) -> bool {
    text.as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn login_prompt_line(line: &str) -> bool {
    let line = line.strip_prefix('\u{feff}').unwrap_or(line);
    starts_with_ascii_ci(
        line,
        "authentication required. please visit the url to log in:",
    ) || starts_with_ascii_ci(line, "waiting for authentication (timeout ")
}

fn tag_name(body: &str) -> &str {
    body.split(['<', '>', '/', ' ', '\t', '\r', '\n', '\x0c'])
        .next()
        .unwrap_or_default()
}

fn allows_markup_prefix(prefix: &str) -> bool {
    let head = prefix.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    head.is_empty() || head.ends_with(':') || status_reason(head).is_some()
}

fn after_model(prefix: &str) -> bool {
    prefix
        .strip_suffix("model")
        .is_some_and(|s| s.is_empty() || s.ends_with(char::is_whitespace))
}

fn parse_tag(body: &str) -> Option<(&str, bool, bool, usize)> {
    let closing = body.starts_with('/');
    let token = body.strip_prefix('/').unwrap_or(body);
    let name = tag_name(token);
    let valid_name =
        name.starts_with(|c: char| c.is_ascii_alphabetic()) || (!closing && name == "!doctype");
    if !valid_name {
        return None;
    }
    let tail = token.split_at(name.len()).1;
    if tail.starts_with('/') && !tail.starts_with("/>") {
        return None;
    }
    let (attrs, after) = match tail.find(['<', '>']) {
        Some(at) if tail.split_at(at).1.starts_with('>') => {
            let (attrs, rest) = tail.split_at(at);
            (attrs, rest.split_at(1).1)
        }
        Some(_) => return None,
        None => (tail, ""),
    };
    let self_closing = !closing && attrs.trim_end().ends_with('/');
    Some((name, closing, self_closing, body.len() - after.len()))
}

#[derive(Default)]
enum MarkupKind {
    #[default]
    None,
    DocHeader,
    Tag {
        name: String,
        depth: usize,
    },
}

#[derive(Default)]
struct Markup {
    in_comment: bool,
    kind: MarkupKind,
}

impl Markup {
    fn is_open(&self) -> bool {
        self.in_comment || !matches!(self.kind, MarkupKind::None)
    }

    fn advance(&mut self, line: &str) {
        if !self.is_open() && !line.contains('<') {
            return;
        }
        let lower = line.to_ascii_lowercase();
        let mut pos = 0;
        if self.in_comment {
            let Some(end) = lower.find("-->") else {
                return;
            };
            self.in_comment = false;
            pos = end + 3;
        }
        for (at, _) in lower.match_indices('<') {
            if at < pos {
                continue;
            }
            let (before, rest) = lower.split_at(at);
            let prefix = before.split_at(pos).1.trim_end();
            let body = rest.split_at(1).1;
            let Some(skip) = self.step(prefix, body) else {
                return;
            };
            pos = at + 1 + skip;
        }
    }

    fn step(&mut self, prefix: &str, body: &str) -> Option<usize> {
        match &mut self.kind {
            MarkupKind::None => self.step_none(prefix, body),
            MarkupKind::DocHeader => Some(self.step_doc_header(body)),
            MarkupKind::Tag { .. } => Some(self.step_tag(body)),
        }
    }

    fn step_none(&mut self, prefix: &str, body: &str) -> Option<usize> {
        if !allows_markup_prefix(prefix) || after_model(prefix) {
            return Some(0);
        }
        if let Some(comment) = body.strip_prefix("!--") {
            let Some(end) = comment.find("-->") else {
                self.in_comment = true;
                return None;
            };
            return Some(end + 6);
        }
        let Some((name, closing, self_closing, consumed)) = parse_tag(body) else {
            return Some(0);
        };
        if !closing && !self_closing {
            self.kind = if name == "!doctype" {
                MarkupKind::DocHeader
            } else {
                MarkupKind::Tag {
                    name: name.to_owned(),
                    depth: 1,
                }
            };
        }
        Some(consumed)
    }

    fn step_doc_header(&mut self, body: &str) -> usize {
        let Some((name, closing, self_closing, consumed)) = parse_tag(body) else {
            return 0;
        };
        if matches!(name, "html" | "body") {
            if closing {
                self.kind = MarkupKind::None;
            } else if !self_closing {
                self.kind = MarkupKind::Tag {
                    name: name.to_owned(),
                    depth: 1,
                };
            }
        }
        consumed
    }

    fn step_tag(&mut self, body: &str) -> usize {
        let Some((name, closing, self_closing, consumed)) = parse_tag(body) else {
            return 0;
        };
        if let MarkupKind::Tag { name: root, depth } = &mut self.kind {
            if name == root {
                if closing {
                    *depth -= 1;
                } else if !self_closing {
                    *depth += 1;
                }
            } else if root == "body" && name == "html" && closing && *depth == 1 {
                *depth = 0;
            }
            if *depth == 0 {
                self.kind = MarkupKind::None;
            }
        }
        consumed
    }
}

#[derive(Default)]
struct CallState {
    depth: usize,
    quote: Option<char>,
}

impl CallState {
    fn advance(&mut self, line: &str) {
        let mut escaped = false;
        for (at, c) in line.char_indices() {
            if self.depth == 0 {
                if c == '(' && question_target(line.split_at(at).0).is_some() {
                    self.depth = 1;
                    self.quote = None;
                    escaped = false;
                }
            } else {
                self.step_open(c, &mut escaped);
            }
        }
    }

    fn step_open(&mut self, c: char, escaped: &mut bool) {
        if *escaped {
            *escaped = false;
            return;
        }
        if c == '\\' {
            *escaped = true;
            return;
        }
        if let Some(q) = self.quote {
            if c == q {
                self.quote = None;
            }
            return;
        }
        match c {
            '\'' | '"' => self.quote = Some(c),
            '(' => self.depth += 1,
            ')' => self.depth -= 1,
            _ => {}
        }
    }
}

/// Stateful incremental line scanner for `agy`'s interactive login prompt.
#[derive(Default)]
pub(super) struct LoginWatch {
    pending: Vec<u8>,
    markup: Markup,
    call: CallState,
}

impl LoginWatch {
    /// Feed newly received stderr bytes; returns the static abort reason on a
    /// completed column-0 login prompt outside open markup or approval calls.
    pub(super) fn push(&mut self, chunk: &[u8]) -> Option<&'static str> {
        for part in chunk.split_inclusive(|&b| matches!(b, b'\n' | b'\r')) {
            if let Some(body) = part
                .strip_suffix(b"\n")
                .or_else(|| part.strip_suffix(b"\r"))
            {
                let aborted = if self.pending.is_empty() {
                    self.line(&String::from_utf8_lossy(body))
                } else {
                    self.pending.extend_from_slice(body);
                    let text = String::from_utf8_lossy(&self.pending).into_owned();
                    self.pending.clear();
                    self.line(&text)
                };
                if aborted.is_some() {
                    return aborted;
                }
            } else {
                self.pending.extend_from_slice(part);
            }
        }
        None
    }

    fn line(&mut self, line: &str) -> Option<&'static str> {
        if !self.markup.is_open() && self.call.depth == 0 {
            if login_prompt_line(line) {
                return Some(LOGIN_REQUIRED);
            }
            self.markup.advance(line);
            if !self.markup.is_open() {
                self.call.advance(line);
            }
        } else if self.markup.is_open() {
            self.markup.advance(line);
        } else {
            self.call.advance(line);
        }
        None
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
