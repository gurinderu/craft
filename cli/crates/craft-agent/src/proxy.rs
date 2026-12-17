//! Proxy page boundaries in pi's output (realm `@nick/craft`, node #1012).

mod excerpt;
mod headers;
mod markup;
mod scan;
#[cfg(test)]
mod tests;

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

// The text before a comment that ends `text`, read forward as the scan reads
// it: a comment closed earlier ends there.
fn trailing_comment(text: &str) -> Option<&str> {
    let text = text.trim_end_matches(space);
    if !(text.ends_with("-->") || text.ends_with("--!>")) {
        return None;
    }
    let (head, body) = text.rsplit_once("<!--")?;
    (markup::comment_end(body) == Some("")).then_some(head)
}

fn reply_start(before: &str) -> Option<&str> {
    let mut prefix = before;
    while let Some(head) = trailing_comment(prefix) {
        prefix = head;
    }
    if standalone(prefix) {
        Some(prefix)
    } else {
        standalone(before).then_some(before)
    }
}

/// `None` when no document was found. An unfinished one runs to the end.
pub(crate) fn reply(message: &str) -> Option<String> {
    filtered(message, |line, _| document(line), reply_start, false)
}

/// As [`reply`], for the model's decoded message: its own excerpts are not
/// pages (realm `@nick/craft`, node #1012).
pub(crate) fn reply_text(message: &str) -> Option<String> {
    filtered(message, |line, _| document(line), reply_start, true)
}

fn filtered(
    message: &str,
    opening: fn(&str, &str) -> Option<usize>,
    start: fn(&str) -> Option<&str>,
    excerpts: bool,
) -> Option<String> {
    if !message.contains('<') {
        return None;
    }
    let lower = message.to_ascii_lowercase();
    let mut scan = Scan::new(&lower, start);
    let mut fence = excerpt::Fence::default();
    let mut safe = String::new();
    let mut at = 0;
    while let Some((head, rest)) = lower.split_at_checked(at)
        && !rest.is_empty()
    {
        let (line, next) = next_line(rest);
        if excerpts && (at == 0 || head.ends_with(['\n', '\r'])) {
            scan.fenced = fence.read(line);
        }
        if let Some(end) = scan.comments(at, line, opening) {
            at = end;
            continue;
        }
        if let Some(open) = opening(line, rest)
            && let Some(prefix) = scan.prefix(at + open)
        {
            let kept = safe.len();
            headers::keep_before(&mut safe, message.split_at(scan.from).1, prefix);
            let words = excerpts && excerpt::words(safe.split_at(kept).1);
            let rest = excerpt::page_end(rest.split_at(open).1, words);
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
