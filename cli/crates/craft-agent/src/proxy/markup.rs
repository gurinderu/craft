//! Find a document boundary across lines, skipping comments, quotes and raw text.

fn name(text: &str) -> &str {
    text.split(['<', '>', '/', ' ', '\t', '\r', '\n', '\x0c'])
        .next()
        .unwrap_or_default()
}

fn tag_end(text: &str) -> Option<&str> {
    let mut quote = None;
    for (at, c) in text.char_indices() {
        match (quote, c) {
            (None, '>') => return text.split_at(at).1.strip_prefix('>'),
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
            return tag_end(tail);
        }
        text = tail;
    }
}

enum Tag<'a> {
    Open(&'a str),
    Close(&'a str),
    Complete,
}

fn single(tag: &str, token: &str) -> bool {
    const VOID: &[&str] = &[
        "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param",
        "source", "track", "wbr",
    ];
    // A slash at the end of an unquoted attribute value belongs to the value.
    VOID.contains(&tag)
        || tag.starts_with(['!', '?'])
        || token.strip_suffix("/>").is_some_and(|head| {
            head == tag || head.ends_with([' ', '\t', '\r', '\n', '\x0c', '\'', '"'])
        })
}

fn starts_tag(body: &str) -> bool {
    body.strip_prefix('/')
        .unwrap_or(body)
        .starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '!' | '?'))
}

fn next_tag<'a>(text: &mut &'a str, suffix: bool) -> Option<Tag<'a>> {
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
        if !starts_tag(body) {
            continue;
        }
        *text = tag_end(body)?;
        if let Some(close) = body.strip_prefix('/') {
            return Some(Tag::Close(name(close)));
        }
        let tag = name(body);
        if suffix && single(tag, body.split_at(body.len() - text.len()).0) {
            return Some(Tag::Complete);
        }
        if RAW.contains(&tag) {
            *text = raw_end(text, tag)?;
            return Some(Tag::Complete);
        }
        return Some(Tag::Open(tag));
    }
}

// Count body roots only outside explicit html. An inner html must close
// before its enclosing body can omit </body>.
fn document_end(mut text: &str) -> Option<&str> {
    let mut html = 0_usize;
    let mut bodies = 0_usize;
    loop {
        match next_tag(&mut text, false)? {
            Tag::Open("html") => html += 1,
            Tag::Close("html") if html > 0 => html -= 1,
            _ if html > 0 => continue,
            Tag::Open("body") => bodies += 1,
            Tag::Close("body") => bodies = bodies.saturating_sub(1),
            Tag::Close("html") if bodies <= 1 => return Some(text),
            Tag::Open(_) | Tag::Close(_) | Tag::Complete => continue,
        }
        if html == 0 && bodies == 0 {
            return Some(text);
        }
    }
}

// The opener is on the closing line. Consume its entire element once, even
// across newlines, counting only nested elements with the same name.
fn element_end(mut text: &str) -> Option<&str> {
    let Tag::Open(root) = next_tag(&mut text, true)? else {
        return Some(text);
    };
    let mut depth = 1_usize;
    while depth != 0 {
        match next_tag(&mut text, true)? {
            Tag::Open(tag) if tag == root => depth += 1,
            Tag::Close(tag) if tag == root => depth -= 1,
            Tag::Open(_) | Tag::Close(_) | Tag::Complete => {}
        }
    }
    Some(text)
}

/// Skip the closing line's suffix, including further documents and elements.
/// Across a line break only an adjacent comment or html closer extends it.
pub(super) fn after(text: &str) -> Option<&str> {
    let mut rest = document_end(text)?;
    while let Some(at) = rest.find(['<', '\r', '\n']) {
        let marker = rest.split_at(at).1;
        let adjacent = marker.trim_start_matches(super::space);
        if let Some(comment) = adjacent.strip_prefix("<!--") {
            rest = comment.split_once("-->")?.1;
        } else if let Some(end) = adjacent
            .strip_prefix("</html")
            .and_then(|tail| tail.trim_start().strip_prefix('>'))
        {
            rest = end;
        } else if let Some(tag) = marker.strip_prefix('<') {
            rest = match name(tag) {
                "html" | "!doctype" => document_end(marker)?,
                _ if starts_tag(tag) => element_end(marker)?,
                _ => tag,
            };
        } else {
            return Some(super::next_line(marker).1);
        }
    }
    Some("")
}
