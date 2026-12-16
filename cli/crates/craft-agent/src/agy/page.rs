//! Filter one process channel before notice redaction or refusal classification
//! (realm @nick/craft, node #995).

mod markup;
#[cfg(test)]
mod tests;

fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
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

#[derive(Default)]
struct Headers {
    start: Option<usize>,
    framed: bool,
    fields: bool,
}

impl Headers {
    // A bare status can introduce a body directly. A colon alone, though,
    // doesn't bind a diagnostic to it as an HTTP response field.
    fn push(&mut self, line: &str, offset: usize) {
        if line.is_empty() {
            self.framed |= self.fields;
            return;
        }
        if let Some(key) = field_name(line) {
            let known = matches!(key, "content-type" | "content-length" | "set-cookie");
            if self.framed || known || (self.start.is_some() && !status(line)) {
                self.start.get_or_insert(offset);
                self.framed |= known;
                self.fields = true;
                return;
            }
        }
        self.fields = false;
        self.framed = http_status(line);
        self.start = (self.framed || (status(line) && !line.contains('<'))).then_some(offset);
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
    filtered(message, |line| {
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

pub(super) fn diagnostics(message: &str) -> String {
    filtered(message, markup::opening)
}

#[test]
fn a_new_status_starts_its_own_response() {
    let before = "HTTP 402 Payment Required\r\n";
    for own in ["403:", "HTTP 403 Forbidden"] {
        assert_eq!(
            diagnostics(&format!("{before}{own} <html>denied</html>")),
            format!("{before}a proxy returned a page\n")
        );
    }
}

fn filtered(message: &str, opening: fn(&str) -> Option<usize>) -> String {
    if !message.contains('<') {
        return message.to_owned();
    }
    let lower = message.to_ascii_lowercase();
    let mut rest = lower.as_str();
    let mut safe = String::new();
    let mut headers = Headers::default();
    while !rest.is_empty() {
        let (line, next) = next_line(rest);
        if let Some(at) = opening(line) {
            let prefix = trim(line.split_at(at).0);
            let framed = headers.framed && !status(prefix) && !http_status(prefix);
            if let Some(start) = headers
                .start
                .filter(|_| framed || (!headers.fields && prefix.is_empty()))
            {
                safe.truncate(start);
            }
            headers = Headers::default();
            safe.push_str("a proxy returned a page\n");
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
