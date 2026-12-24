//! Proxy page boundaries in pi's output (realm `@nick/craft`, node #1012).

mod headers;
mod markup;
#[cfg(test)]
mod proptests;
mod scan;
#[cfg(test)]
mod tests;

use crate::agy::page_end;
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

fn is_document(tail: &str) -> bool {
    tail.strip_prefix("<html")
        // As minifiers write it.
        .or_else(|| tail.strip_prefix("<!doctypehtml"))
        .or_else(|| tail.strip_prefix("<!doctype"))
        .is_some_and(|rest| {
            rest.is_empty() || rest.starts_with(['>', '/', ' ', '\t', '\x0c', '\r', '\n'])
        })
}

pub(crate) fn document(line: &str) -> Option<usize> {
    line.match_indices('<')
        .find_map(|(at, _)| is_document(line.split_at(at).1).then_some(at))
}

/// `text` without the comments that open a page. Words before one on its line are the page's own;
/// a refusal on the line above stays apart from it (realm `@nick/craft`, node #1012).
pub(crate) fn uncommented(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut safe = String::new();
    let (mut kept, mut rest) = (0, lower.as_str());
    while let Some(open) = rest.find('<') {
        let tail = rest.split_at(open).1;
        if is_document(tail) {
            rest = page_end(tail).unwrap_or_default();
        } else if tail.starts_with("<!--") {
            let after = tail.split_at(scan::comments(tail)).1;
            if after.len() == tail.len() {
                break;
            }
            rest = after.trim_start_matches(space);
            if is_document(rest) {
                let before = text.split_at(lower.len() - tail.len()).0.split_at(kept).1;
                let (above, gap) = before.split_at(before.trim_end_matches(space).len());
                let line = above.rsplit(['\r', '\n']).next().unwrap_or_default();
                safe.push_str(before);
                // A bare status above the page is the page's, as without the comment.
                if gap.contains(['\r', '\n']) && line.contains(char::is_alphabetic) {
                    safe.push('\n');
                }
                kept = lower.len() - rest.len();
            }
        } else {
            rest = tail.split_at(1).1;
        }
    }
    safe.push_str(text.split_at(kept).1);
    safe
}

// Only a standalone page can interrupt a reply. Leave inline examples and
// serialized events (including their quoted markup) intact.

/// `None` when no document was found. An unfinished one runs to the end.
pub(crate) fn reply(message: &str) -> Option<String> {
    if !message.contains('<') {
        return None;
    }
    let lower = message.to_ascii_lowercase();
    let mut scan = Scan::new(&lower);
    let mut safe = String::new();
    let mut at = 0;
    while let Some((_, rest)) = lower.split_at_checked(at)
        && let Some(open) = document(rest)
    {
        let doc = at + open;
        if let Some(prefix) = scan.prefix(doc) {
            headers::keep_before(&mut safe, message.split_at(scan.from).1, prefix);
            let after = markup::after(rest.split_at(open).1).unwrap_or_default();
            at = lower.len() - after.len();
            // Give back the channel's LF the page's closing line consumed, or
            // the retained text would run into the next line.
            if !safe.is_empty() && !safe.ends_with('\n') && lower.split_at(at).0.ends_with('\n') {
                safe.push('\n');
            }
            scan.reset(at);
        } else {
            at = doc + 1;
        }
    }
    if scan.from == 0 {
        return None;
    }
    safe.push_str(message.split_at(scan.from).1);
    Some(safe)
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

fn opens_after(lower: &str, at: usize) -> bool {
    let after = lower.split_at(at).1;
    let rest = after.trim_start_matches(space);
    if at > 0
        && after
            .chars()
            .take_while(|&c| space(c))
            .all(|c| !matches!(c, '\r' | '\n'))
    {
        return is_document(rest);
    }
    let (line, _) = next_line(rest);
    opening_status(line)
        || document(line).is_some_and(|open| open == 0 || opening_status(line.split_at(open).0))
        || line
            .find("<!--")
            .is_some_and(|open| opening_status(line.split_at(open).0))
}

// Checks the opening line at offset 0 and after each leading complete comment
// (including speculative inner `<!--!>` / `<!---!>` closures).
fn opens_as_page(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    scan::opens_past_comments(&lower, opens_after)
}
