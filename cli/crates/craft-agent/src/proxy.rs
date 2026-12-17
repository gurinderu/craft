//! Document boundaries shared by host output readers (node #1012).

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

fn reply_start(before: &str) -> Option<&str> {
    let mut prefix = before;
    while let Some((head, _)) = prefix
        .trim_end_matches(space)
        .strip_suffix("-->")
        .and_then(|s| s.rsplit_once("<!--"))
    {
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
    filtered(message, |line, _| document(line), reply_start)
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
