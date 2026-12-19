//! Filter one process channel before notice redaction or refusal classification
//! (realm @nick/craft, nodes #995, #1010).

mod markup;
#[cfg(test)]
mod tests;

const PAGE: &str = "a proxy returned a page\n";

fn space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn trim(text: &str) -> &str {
    text.trim_matches(space)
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

fn field_name(line: &str) -> Option<&str> {
    let (key, _) = line.split_once(':')?;
    (!key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)))
    .then_some(key)
}

fn known_header(key: &str) -> bool {
    matches!(
        key,
        "content-type"
            | "content-length"
            | "set-cookie"
            | "server"
            | "date"
            | "retry-after"
            | "cache-control"
            | "transfer-encoding"
            | "location"
            | "connection"
            | "vary"
            | "via"
            | "etag"
            | "expires"
            | "last-modified"
            | "www-authenticate"
            | "content-encoding"
            | "strict-transport-security"
    )
}

#[derive(Default)]
struct Headers {
    start: Option<usize>,
    confirmed: bool,
    has_fields: bool,
    in_body: bool,
    saw_body: bool,
}

impl Headers {
    // A bare status can introduce a body directly. Ordinary log labels (Warning:, Error:)
    // never bind to an unframed status as HTTP response fields.
    fn push(&mut self, line: &str, offset: usize) {
        if self.in_body {
            if line.is_empty() {
                if self.saw_body {
                    *self = Self::default();
                }
            } else {
                self.saw_body = true;
            }
            return;
        }
        if line.is_empty() {
            if self.confirmed {
                self.in_body = true;
            } else {
                *self = Self::default();
            }
            return;
        }
        if !status(line)
            && let Some(key) = field_name(line)
        {
            let known = known_header(key);
            let tentative =
                key.starts_with("x-") || key.starts_with("x_") || key.starts_with("cf-");
            if self.confirmed || known || tentative {
                self.start.get_or_insert(offset);
                self.confirmed |= known;
                self.has_fields = true;
                return;
            }
        }
        self.has_fields = false;
        self.confirmed = http_status(line);
        self.start = (self.confirmed || (status(line) && !line.contains('<'))).then_some(offset);
    }

    fn truncate_to(&self, prefix: &str) -> Option<usize> {
        let bound = self.in_body
            || (self.confirmed && !status(prefix) && !http_status(prefix))
            || (!self.has_fields && prefix.is_empty());
        self.start.filter(|_| bound)
    }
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

/// Strip proxy documents from one Pi channel, retaining Pi's narrower
/// document signatures: a bracketed error like `403: <gateway/>` is a refusal.
#[must_use]
pub fn pi_diagnostics(message: &str) -> String {
    filtered(message, |line, _| {
        line.match_indices('<').find_map(|(at, _)| {
            let tail = line.split_at(at).1;
            (tail.starts_with("<html") || tail.starts_with("<!doctype")).then_some(at)
        })
    })
}

#[test]
fn pi_only_filters_documents_and_preserves_a_separate_bracketed_error() {
    let error = "403: <gateway/>";
    for page in ["<HtML>x</HTML>", "<!DOCTYPE html>\n<body>x</body>"] {
        assert_eq!(
            pi_diagnostics(&format!("{error}\n{page}\n{error}")),
            format!("{error}\na proxy returned a page\n{error}"),
        );
    }
    let title = "<title>Forbidden</title>\nprivate-marker\n<p>Denied</p>";
    assert_eq!(pi_diagnostics(title), title);
    assert_eq!(
        pi_diagnostics(&format!("<!doctype html>{title}")),
        "a proxy returned a page\n"
    );
}

fn strip_cookies(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let (line, next) = next_line(rest);
        if !line
            .trim_matches(space)
            .split_once(':')
            .is_some_and(|(key, _)| key.trim_end().eq_ignore_ascii_case("set-cookie"))
        {
            safe.push_str(rest.split_at(rest.len() - next.len()).0);
        }
        rest = next;
    }
    safe
}

pub(super) fn diagnostics(message: &str) -> String {
    // A truncated or plain-text response may never open a document.
    strip_cookies(&filtered(message, markup::openings(message)))
}

fn filtered(message: &str, opening: impl Fn(&str, &str) -> Option<usize>) -> String {
    if !message.contains('<') {
        return message.to_owned();
    }
    let lower = message.to_ascii_lowercase();
    let mut rest = lower.as_str();
    let mut safe = String::new();
    let mut headers = Headers::default();
    while !rest.is_empty() {
        let (line, next) = next_line(rest);
        if let Some(at) = opening(line, rest) {
            let prefix = trim(line.split_at(at).0);
            if let Some(start) = headers.truncate_to(prefix) {
                safe.truncate(start);
            }
            headers = Headers::default();
            safe.push_str(PAGE);
            rest = markup::after(rest.split_at(at).1).unwrap_or_default();
        } else {
            headers.push(trim(line), safe.len());
            let original = message.split_at(message.len() - rest.len()).1;
            safe.push_str(original.split_at(rest.len() - next.len()).0);
            rest = next;
        }
    }
    safe
}
