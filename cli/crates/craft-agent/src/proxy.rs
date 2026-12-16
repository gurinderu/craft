//! Document boundaries shared by host output readers (node #1012).

mod headers;
mod markup;
#[cfg(test)]
mod tests;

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
    let mut rest = lower.as_str();
    let mut safe = String::new();
    let mut from = 0;
    while !rest.is_empty() {
        let (line, next) = next_line(rest);
        if let Some(at) = opening(line, rest) {
            let document = rest.split_at(at).1;
            let before = lower
                .split_at(lower.len() - document.len())
                .0
                .split_at(from)
                .1;
            if let Some(prefix) = start(before) {
                headers::keep_before(&mut safe, message.split_at(from).1, prefix);
                rest = markup::after(document).unwrap_or_default();
                from = lower.len() - rest.len();
                continue;
            }
        }
        rest = next;
    }
    if from == 0 {
        return None;
    }
    safe.push_str(message.split_at(from).1);
    Some(safe)
}
