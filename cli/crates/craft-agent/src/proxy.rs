//! Proxy page boundaries in pi's output (realm `@nick/craft`, node #1012).

mod headers;
mod markup;
mod scan;
#[cfg(test)]
mod tests;

use crate::pi::answer;
use scan::Scan;

pub(crate) fn space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn status(line: &str) -> bool {
    line.split_at_checked(3).is_some_and(|(code, rest)| {
        code.bytes().all(|b| b.is_ascii_digit())
            && (rest.is_empty() || rest.starts_with([':', ' ', '\t']))
    })
}

fn http_status(line: &str) -> bool {
    line.split_once(char::is_whitespace)
        .is_some_and(|(prefix, rest)| {
            (prefix == "http" || prefix.starts_with("http/")) && status(rest.trim_start())
        })
}

fn next_line(input: &str) -> (&str, &str) {
    let Some(end) = input.find(['\r', '\n']) else {
        return (input, "");
    };
    let (line, tail) = input.split_at(end);
    let tail = tail
        .strip_prefix("\r\n")
        .unwrap_or_else(|| tail.split_at(1).1);
    (line, tail)
}

fn document(line: &str) -> Option<usize> {
    line.match_indices('<').find_map(|(at, _)| {
        let tail = line.split_at(at).1;
        let rest = tail
            .strip_prefix("<html")
            .or_else(|| tail.strip_prefix("<!doctype"))?;
        (rest.is_empty() || rest.starts_with(['>', '/', ' ', '\t', '\x0c'])).then_some(at)
    })
}

// Only a standalone page can interrupt a reply. Leave inline examples and
// serialized events (including their quoted markup) intact.
fn standalone(before: &str) -> bool {
    let line = before.rsplit(['\r', '\n']).next().unwrap_or_default();
    let prefix = line.trim_matches(space);
    let bare = prefix.strip_suffix(':').unwrap_or(prefix).len() == 3 && status(prefix);
    let http = http_status(prefix) && !prefix.contains(['{', '"']);
    prefix.is_empty() || bare || http
}

// The earliest standalone prefix whose remaining text is complete HTML
// comments, read forward as `scan::comments` reads them.
fn before_comments(text: &str) -> Option<&str> {
    let text = text.trim_end_matches(space);
    let mut at = 0;
    while let Some(offset) = text.split_at(at).1.find("<!--") {
        let start = at + offset;
        let (head, tail) = text.split_at(start);
        let len = if standalone(head) {
            scan::comments(tail)
        } else {
            0
        };
        if len == tail.len() {
            return Some(head);
        }
        at = start + len.max("<!--".len());
    }
    None
}

fn reply_start(before: &str) -> Option<&str> {
    before_comments(before).or_else(|| standalone(before).then_some(before))
}

/// `None` when no document was found. An unfinished one runs to the end.
pub(crate) fn reply(message: &str) -> Option<String> {
    filtered(message, |line, _| document(line), reply_start)
}

/// As [`reply`], for the model's decoded message (realm `@nick/craft`, node #1012):
/// text that opens as a page or a status line is read as raw output; otherwise
/// a valid `craft-answer` block leaves the model's words unfiltered.
pub(crate) fn reply_text(message: &str) -> Option<String> {
    if opens_as_page(message) || answer::fenced(message).is_none() {
        reply(message)
    } else {
        None
    }
}

fn opening_status(text: &str) -> bool {
    let trimmed = text.trim_end_matches(space);
    status(trimmed) || http_status(trimmed)
}

// The first line past leading blanks, BOMs and complete comments.
fn opens_as_page(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    let rest = lower.split_at(scan::comments(&lower)).1;
    let (line, _) = next_line(rest.trim_start_matches(space));
    opening_status(line)
        || document(line).is_some_and(|at| at == 0 || opening_status(line.split_at(at).0))
        || line
            .find("<!--")
            .is_some_and(|at| opening_status(line.split_at(at).0))
}

fn filtered(
    message: &str,
    opening: fn(&str, &str) -> Option<usize>,
    start: fn(&str) -> Option<&str>,
) -> Option<String> {
    if !message.contains('<') {
        return None;
    }
    let lower = message.to_ascii_lowercase();
    let mut scan = Scan::new(&lower, start);
    let mut safe = String::new();
    let mut at = 0;
    while let Some((_, rest)) = lower.split_at_checked(at)
        && !rest.is_empty()
    {
        let (line, next) = next_line(rest);
        if let Some(end) = scan.comments(at, line, opening) {
            at = end;
            continue;
        }
        if let Some(open) = opening(line, rest)
            && let Some(prefix) = scan.prefix(at + open)
        {
            headers::keep_before(&mut safe, message.split_at(scan.from).1, prefix);
            let rest = markup::after(rest.split_at(open).1).unwrap_or_default();
            at = lower.len() - rest.len();
            // Give back the channel's LF the page's closing line consumed, or
            // the retained text would run into the next line.
            if !safe.is_empty() && !safe.ends_with('\n') && lower.split_at(at).0.ends_with('\n') {
                safe.push('\n');
            }
            scan.reset(at);
            continue;
        }
        at = lower.len() - next.len();
        scan.line = at;
    }
    if scan.from == 0 {
        return None;
    }
    safe.push_str(message.split_at(scan.from).1);
    Some(safe)
}
