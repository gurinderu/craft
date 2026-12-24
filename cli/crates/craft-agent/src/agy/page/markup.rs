//! Consume one stream: quotes, comments, and raw text all cross line boundaries
//! (realm @nick/craft, nodes #995, #1010).

use std::collections::{HashMap, HashSet};

fn document(tag: &str) -> bool {
    matches!(
        tag,
        "!doctype" | "!doctypehtml" | "head" | "title" | "meta" | "link" | "script" | "style"
    )
}

fn void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn name(text: &str) -> &str {
    text.split(['<', '>', '/', ' ', '\t', '\r', '\n', '\x0c'])
        .next()
        .unwrap_or_default()
}

// A bare <identifier> is ambiguous. Accept explicit markup syntax or
// a standard HTML container, but never a comparison like `< 8192`.
fn explicit(body: &str) -> bool {
    if body.starts_with("!--") {
        return true;
    }
    let tag = name(body);
    let Some(tail) = body.strip_prefix(tag) else {
        return false;
    };
    if tail.starts_with('/') && !tail.starts_with("/>") {
        return false;
    }
    document(tag)
        || matches!(tag, "html" | "body" | "?xml")
        || (tag.starts_with(|c: char| c.is_ascii_alphabetic())
            && (tail.trim_start().starts_with("/>")
                || matches!(
                    tag,
                    "div" | "p" | "pre" | "main" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                )
                || (tail.starts_with(char::is_whitespace)
                    && tail
                        .split(['<', '>'])
                        .next()
                        .is_some_and(|attrs| attrs.contains('=')))))
}

// Pair names backwards once. An unpaired identifier neither borrows a
// later fragment's close nor searches the channel again (realm @nick/craft, node #1010).
fn pairs(message: &str) -> HashSet<usize> {
    let mut closes = HashMap::<String, usize>::new();
    let mut paired = HashSet::new();
    for (at, _) in message.rmatch_indices('<') {
        let body = message.split_at(at + 1).1;
        let token = body.strip_prefix('/').unwrap_or(body);
        let tag = name(token);
        let tail = token.split_at(tag.len()).1;
        if !tag.starts_with(|c: char| c.is_ascii_alphabetic()) || !paired_syntax(tail) {
            continue;
        }
        if body.starts_with('/') {
            *closes.entry(tag.to_ascii_lowercase()).or_default() += 1;
        } else if let Some(n) = closes
            .get_mut(&tag.to_ascii_lowercase())
            .filter(|n| **n > 0)
        {
            *n -= 1;
            paired.insert(at);
        }
    }
    paired
}

fn paired_syntax(tail: &str) -> bool {
    tail.starts_with('>')
        || tail.starts_with(char::is_whitespace)
            && matches!(
                tag_end(tail.split('<').next().unwrap_or_default()),
                Some((false, _))
            )
}

fn model(prefix: &str, body: &str) -> bool {
    if !prefix
        .strip_suffix("model")
        .is_some_and(|s| s.is_empty() || s.ends_with(char::is_whitespace))
    {
        return false;
    }
    let Some((id, _)) = body.split_once(['<', '>']) else {
        return false;
    };
    id.split(['/', ':']).all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

pub(super) fn openings(message: &str) -> impl Fn(&str, &str) -> Option<usize> {
    let paired = pairs(message);
    move |line, rest| {
        let head = line.split_once('<')?.0.trim_matches(super::space);
        let response = head.is_empty() || super::status(head) || super::http_status(head);
        let start = message.len() - rest.len();
        line.match_indices('<').find_map(|(at, _)| {
            let (prefix, token) = line.split_at(at);
            let prefix = prefix.trim_end();
            let body = token.strip_prefix('<')?;
            if !(response || prefix.ends_with(':'))
                || prefix.ends_with(['\'', '"', '`'])
                || model(prefix, body)
            {
                return None;
            }
            (explicit(body) || paired.contains(&(start + at))).then_some(at)
        })
    }
}

enum Attr {
    Normal,
    AfterEq,
    Unquoted,
    Quoted(char),
}

// Track attribute values so a slash ending an unquoted URL (`url=https://x/`)
// never looks self-closing.
fn tag_end(text: &str) -> Option<(bool, &str)> {
    let mut state = Attr::Normal;
    let mut slash = false;
    for (at, c) in text.char_indices() {
        match state {
            Attr::Quoted(q) => {
                if c == q {
                    state = Attr::Normal;
                }
                slash = false;
            }
            Attr::AfterEq | Attr::Unquoted if c == '>' => {
                return Some((false, text.split_at(at).1.strip_prefix('>')?));
            }
            Attr::AfterEq if !c.is_whitespace() => {
                state = if matches!(c, '\'' | '"') {
                    Attr::Quoted(c)
                } else {
                    Attr::Unquoted
                };
                slash = false;
            }
            Attr::Unquoted if c.is_whitespace() => {
                state = Attr::Normal;
                slash = false;
            }
            Attr::Normal if c == '>' => {
                return Some((slash, text.split_at(at).1.strip_prefix('>')?));
            }
            Attr::Normal if c == '=' => {
                state = Attr::AfterEq;
                slash = false;
            }
            Attr::Normal => slash = c == '/',
            Attr::AfterEq | Attr::Unquoted => {}
        }
    }
    None
}

fn raw_end<'a>(mut text: &'a str, tag: &str) -> Option<&'a str> {
    loop {
        let (_, tail) = text.split_once("</")?;
        if name(tail) == tag {
            return tag_end(tail).map(|(_, rest)| rest);
        }
        text = tail;
    }
}

#[derive(Clone, Copy)]
struct Tag<'a> {
    name: &'a str,
    closing: bool,
    empty: bool,
}

fn next_tag<'a>(text: &mut &'a str) -> Option<Tag<'a>> {
    const RAW: &[&str] = &[
        "script", "style", "textarea", "title", "iframe", "xmp", "noembed", "noframes",
    ];
    loop {
        let (_, body) = text.split_once('<')?;
        *text = body;
        if let Some(comment) = body.strip_prefix("!--") {
            *text = comment.split_once("-->")?.1;
            continue;
        }
        let closing = body.starts_with('/');
        let tag = name(body.strip_prefix('/').unwrap_or(body));
        if !tag.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '!' | '?')) {
            continue;
        }
        let (self_closing, tail) = tag_end(body)?;
        *text = tail;
        if tag == "?xml" {
            continue;
        }
        let mut empty = (self_closing || void_tag(tag)) && !matches!(tag, "html" | "body");
        if !closing && RAW.contains(&tag) {
            if let Some(rest) = raw_end(tail, tag) {
                *text = rest;
                empty = true;
            } else if !self_closing {
                return None;
            }
        }
        return Some(Tag {
            name: tag,
            closing,
            empty,
        });
    }
}

fn close_tag<'a>(text: &mut &'a str, root: Tag<'a>) -> Option<()> {
    let mut depth = usize::from(!root.closing && !root.empty);
    let mut nested_html = 0usize;
    while depth != 0 {
        let tag = next_tag(text)?;
        if tag.name == root.name {
            match (tag.closing, tag.empty) {
                (true, _) => depth -= 1,
                (false, false) => depth += 1,
                (false, true) => {}
            }
        } else if root.name == "body" && tag.name == "html" {
            match (tag.closing, nested_html, depth) {
                (true, 1.., _) => nested_html -= 1,
                (true, 0, 1) => depth = 0,
                (false, _, _) => nested_html += 1,
                (true, 0, _) => {}
            }
        }
    }
    Some(())
}

fn trailing(mut text: &str) -> Option<&str> {
    loop {
        let Some(at) = text.find(['<', '\r', '\n']) else {
            return Some("");
        };
        let tail = text.split_at(at).1;
        if tail.starts_with(['\r', '\n']) {
            return Some(super::next_line(tail).1);
        }
        let body = tail.split_at(1).1;
        if let Some(comment) = body.strip_prefix("!--") {
            text = comment.split_once("-->")?.1;
            continue;
        }
        let closing = body.starts_with('/');
        let tag = name(body.strip_prefix('/').unwrap_or(body));
        if !tag.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '!' | '?')) {
            text = body;
            continue;
        }
        if closing || tag.starts_with(['!', '?']) {
            text = tag_end(body)?.1;
            continue;
        }
        text = tail;
        let root = next_tag(&mut text)?;
        close_tag(&mut text, root)?;
    }
}

fn leading_comments(mut text: &str) -> Option<Result<&str, &str>> {
    while let Some(comment) = text.strip_prefix("<!--") {
        let after = comment.split_once("-->")?.1;
        let trimmed = after.trim_start();
        if trimmed.starts_with("<!--") {
            text = trimmed;
            continue;
        }
        let attaches = trimmed.strip_prefix('<').is_some_and(|body| {
            let tag = name(body);
            document(tag) || matches!(tag, "html" | "body" | "?xml")
        });
        return if attaches {
            Some(Ok(trimmed))
        } else {
            Some(Err(after))
        };
    }
    Some(Ok(text))
}

/// A title or head can start an HTML document with an omitted root.
/// Only an actual document/body end is a boundary in that case.
pub(super) fn after(text: &str) -> Option<&str> {
    let mut text = match leading_comments(text)? {
        Ok(rest) => rest,
        Err(after_comment) => return trailing(after_comment),
    };
    let mut root = next_tag(&mut text)?;
    if document(root.name) {
        while !matches!(root.name, "html" | "body") {
            root = next_tag(&mut text)?;
        }
    }
    close_tag(&mut text, root)?;
    trailing(text)
}
