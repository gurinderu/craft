//! Consume one stream: quotes, comments, and raw text all cross line boundaries.

fn document(tag: &str) -> bool {
    matches!(
        tag,
        "!doctype" | "head" | "title" | "meta" | "link" | "script" | "style"
    )
}

fn name(text: &str) -> &str {
    text.split(['<', '>', '/', ' ', '\t', '\r', '\n', '\x0c'])
        .next()
        .unwrap_or_default()
}

pub(super) fn opening(line: &str) -> Option<usize> {
    line.match_indices('<').find_map(|(at, _)| {
        let body = line.split_at(at).1.strip_prefix('<')?;
        let tag = name(body);
        let tail = body.strip_prefix(tag)?;
        (document(tag)
            || matches!(tag, "html" | "body" | "?xml")
            || body.starts_with("!--")
            || fragment(tag, tail))
        .then_some(at)
    })
}

// A bare <identifier> is ambiguous. Accept explicit markup syntax or
// a standard HTML container, but never a comparison like `< 8192`.
fn fragment(tag: &str, tail: &str) -> bool {
    if !tag.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return false;
    }
    tail.trim_start().starts_with("/>")
        || matches!(
            tag,
            "div" | "p" | "pre" | "main" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
        )
        || tail.starts_with(char::is_whitespace)
            && tail
                .split(['<', '>'])
                .next()
                .is_some_and(|attrs| attrs.contains('='))
        || tail.strip_prefix('>').is_some_and(|rest| {
            rest.split_once('<')
                .is_some_and(|(_, end)| end.strip_prefix('/').is_some_and(|s| name(s) == tag))
        })
}

fn tag_end(text: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    for (at, c) in text.char_indices() {
        match (quote, c) {
            (None, '>') => {
                let (inside, end) = text.split_at(at);
                return Some((inside, end.strip_prefix('>')?));
            }
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            _ => {}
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

fn trailing(mut text: &str) -> Option<&str> {
    loop {
        text = text.trim_start_matches(|c: char| c.is_whitespace() && !matches!(c, '\r' | '\n'));
        if text.is_empty() || text.starts_with(['\r', '\n']) {
            return Some(super::next_line(text).1);
        }
        if let Some(end) = text.strip_prefix("</html") {
            text = end.trim_start().strip_prefix('>')?;
        } else {
            text = text.strip_prefix("<!--")?.split_once("-->")?.1;
        }
    }
}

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
        let (inside, tail) = tag_end(body)?;
        *text = tail;
        if tag == "?xml" {
            continue;
        }
        if !closing && RAW.contains(&tag) {
            *text = raw_end(tail, tag)?;
        }
        return Some(Tag {
            name: tag,
            closing,
            empty: inside.ends_with('/'),
        });
    }
}

/// A title or head can start an HTML document with an omitted root.
/// Only an actual document/body end is a boundary in that case.
pub(super) fn after(mut text: &str) -> Option<&str> {
    let mut root = next_tag(&mut text)?;
    if document(root.name) {
        while !matches!(root.name, "html" | "body") {
            root = next_tag(&mut text)?;
        }
    }
    let mut depth = usize::from(!root.closing && !root.empty);
    while depth != 0 {
        let tag = next_tag(&mut text)?;
        if tag.name == root.name {
            match (tag.closing, tag.empty) {
                (true, _) => depth -= 1,
                (false, false) => depth += 1,
                (false, true) => {}
            }
        }
    }
    trailing(text)
}
