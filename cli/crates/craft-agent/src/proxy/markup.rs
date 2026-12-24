//! Find a document boundary across lines, skipping comments, quotes and raw text.

mod raw;
mod scope;
mod tag;

use raw::raw_end;
use scope::{Scope, Start};
use tag::tag_end;

fn name(text: &str) -> &str {
    text.split(['<', '>', '/', ' ', '\t', '\r', '\n', '\x0c'])
        .next()
        .unwrap_or_default()
}

enum Tag<'a> {
    Open(&'a str),
    Close(&'a str),
    Complete,
}

/// The text after a comment whose `<!--` precedes `body`. HTML ends it at
/// `-->` or `--!>`, and an empty one at once: `<!-->` and `<!--->`.
pub(super) fn comment_end(body: &str) -> Option<&str> {
    if let Some(rest) = body.strip_prefix('>').or_else(|| body.strip_prefix("->")) {
        return Some(rest);
    }
    body.match_indices('-').find_map(|(at, _)| {
        let tail = body.split_at(at + 1).1;
        tail.strip_prefix("->").or_else(|| tail.strip_prefix("-!>"))
    })
}

fn starts_tag(body: &str) -> bool {
    body.strip_prefix('/')
        .unwrap_or(body)
        .starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '!' | '?'))
}

fn next_tag<'a>(text: &mut &'a str, suffix: bool, scope: &mut Scope<'a>) -> Option<Tag<'a>> {
    loop {
        let (_, body) = text.split_once('<')?;
        *text = body;
        if let Some(comment) = body.strip_prefix("!--") {
            *text = comment_end(comment)?;
            continue;
        }
        if let Some(cdata) = body.strip_prefix("![cdata[").filter(|_| scope.cdata()) {
            *text = cdata.split_once("]]>")?.1;
            continue;
        }
        if !starts_tag(body) {
            continue;
        }
        *text = tag_end(body)?;
        if let Some(close) = body.strip_prefix('/') {
            let tag = name(close);
            scope.close(tag);
            return Some(Tag::Close(tag));
        }
        let tag = name(body);
        return Some(
            match scope.start(tag, body.split_at(body.len() - text.len()).0, suffix) {
                Start::Complete => Tag::Complete,
                Start::Raw => {
                    *text = raw_end(text, tag)?;
                    Tag::Complete
                }
                Start::Open => Tag::Open(tag),
            },
        );
    }
}

// Count body roots only outside explicit html. An inner html must close
// before its enclosing body can omit </body>.
fn document_end(mut text: &str) -> Option<&str> {
    let mut html = 0_usize;
    let mut bodies = 0_usize;
    let mut scope = Scope::default();
    loop {
        match next_tag(&mut text, false, &mut scope)? {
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
    let mut scope = Scope::default();
    let Tag::Open(root) = next_tag(&mut text, true, &mut scope)? else {
        return Some(text);
    };
    let mut depth = 1_usize;
    while depth != 0 {
        match next_tag(&mut text, true, &mut scope)? {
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
            rest = comment_end(comment)?;
        } else if let Some(end) = adjacent
            .strip_prefix("</html")
            .and_then(|tail| tail.trim_start().strip_prefix('>'))
        {
            rest = end;
        } else if super::is_document(marker) {
            rest = document_end(marker)?;
        } else if let Some(tag) = marker.strip_prefix('<') {
            rest = if starts_tag(tag) {
                element_end(marker)?
            } else {
                tag
            };
        } else {
            return Some(super::next_line(marker).1);
        }
    }
    Some("")
}
