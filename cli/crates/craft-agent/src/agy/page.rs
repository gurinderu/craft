//! Filter both failed-process channels before duplicating result.error or redacting
//! individual notice lines (realm @nick/craft, node #995).

fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

fn status(line: &str) -> bool {
    let text = if line.starts_with("http/") {
        line.split_once(char::is_whitespace)
            .map_or("", |(_, rest)| rest.trim_start())
    } else {
        line
    };
    text.split_at_checked(3).is_some_and(|(code, rest)| {
        code.bytes().all(|b| b.is_ascii_digit())
            && (rest.is_empty() || rest.starts_with([':', ' ', '\t']))
    })
}

/// A markup body starts a line or follows a status. A model named in angle
/// brackets in a refusal (`403 Forbidden for model <x>`) isn't a body.
fn opening(line: &str) -> Option<(&str, &str)> {
    let (prefix, body) = line.split_once('<')?;
    let prefix = trim(prefix);
    let tag = body.split([' ', '\t', '/', '>']).next()?;
    let page = matches!(tag, "html" | "body" | "head" | "!doctype" | "?xml");
    if page || prefix.is_empty() || (status(prefix) && !prefix.ends_with("model")) {
        Some((prefix, body))
    } else {
        None
    }
}

fn root(mut body: &str) -> &str {
    while let Some(end) = prologue(body) {
        let Some((_, rest)) = body.split_once(end) else {
            break;
        };
        let Some(next) = rest.trim_start().strip_prefix('<') else {
            break;
        };
        body = next;
    }
    if body.starts_with("!doctype") {
        return "html";
    }
    body.split([' ', '\t', '/', '>']).next().unwrap_or_default()
}

fn prologue(body: &str) -> Option<&'static str> {
    if body.starts_with("!--") {
        Some("-->")
    } else {
        body.starts_with("?xml").then_some("?>")
    }
}

/// Only resume on a new line after the outer element closes. With truncated
/// markup the rest of this channel is not a trustworthy diagnostic.
fn skip_page<'a>(body: &str, lines: &mut impl Iterator<Item = &'a str>) {
    let name = root(body);
    if let Some(end) = prologue(name) {
        if !body.ends_with(end) {
            lines.find(|line| line.trim_end().ends_with(end));
        }
        return;
    }
    let mut depth = 0;
    if !closed(&format!("<{body}"), name, &mut depth) {
        lines.find(|line| closed(&line.to_ascii_lowercase(), name, &mut depth));
    }
}

fn closed(line: &str, name: &str, depth: &mut usize) -> bool {
    let mut ended = false;
    for part in line.split('<').skip(1) {
        let (tag, tail) = part.split_once('>').unwrap_or((part, part));
        let tag = tag.trim_end();
        let closing = tag.strip_prefix('/') == Some(name);
        let empty = tag
            .strip_suffix('/')
            .and_then(|t| t.split_whitespace().next())
            == Some(name);
        if closing {
            *depth = depth.saturating_sub(1);
        } else if !empty && tag.split_whitespace().next() == Some(name) {
            *depth += 1;
        }
        ended = (closing || empty) && tail.trim().is_empty();
    }
    ended && *depth == 0
}

fn header_field(line: &str) -> bool {
    line.split_once(':').is_some_and(|(key, _)| {
        key.starts_with(|c: char| c.is_ascii_alphabetic())
            && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

pub(super) fn diagnostics(message: &str) -> String {
    if !message.contains('<') {
        return message.to_owned();
    }
    let mut safe = String::new();
    let mut header = None;
    let mut lines = message.split_inclusive(['\r', '\n']);
    while let Some(raw) = lines.next() {
        let line = trim(raw).to_ascii_lowercase();
        if let Some((prefix, body)) = opening(&line) {
            if let Some(start) = header.take().filter(|_| prefix.is_empty()) {
                safe.truncate(start);
            }
            safe.push_str("a proxy returned a page");
            skip_page(body, &mut lines);
            safe.push('\n');
        } else {
            if !line.is_empty() && !header_field(&line) {
                header = status(&line).then_some(safe.len());
            }
            safe.push_str(raw);
        }
    }
    safe
}

#[test]
fn markup_bodies_replace_their_status_and_only_their_own_lines() {
    for page in [
        "403: <body>gateway denied the request</body>",
        "403 \n <h1>Denied</h1>",
        "403:<title>Forbidden</title>",
        "403<gateway/>",
        "403 Forbidden: <html>denied</html>",
        "403 Forbidden: <body>gateway denied the request</body>",
        "403: \u{feff}<head>Denied</head>",
        "403 Forbidden <body>Authentication required</body>",
        " 403: <body>Insufficient Balance</body>",
        "\u{feff} 402 Payment Required <html>denied</html>",
        "403 Forbidden <body>429 Too Many Requests</body>",
        "429 Too Many Requests: <body>private-marker</body>",
        "502 Bad Gateway <html>Authentication required</html>",
        "403: Forbidden: <body>Insufficient Balance</body>",
        "403 Access Denied: <body>Authentication required</body>",
        "403 Forbidden\n<body>Authentication required</body>",
        "HTTP/2 403 Request Blocked\r\n\r\n<HTML>\n</body>\n402\n</HTML>",
        "403 Request Blocked\n<body>Insufficient Balance</body>",
        "429 Too Many Requests\r\nContent-Type: text/html\r\n\r\n<html>private</html>",
        "403: <!-- gateway --><html>\nInsufficient Balance\n</html>",
        "403: <!-- gateway --><body>\nInsufficient Balance\n</body>",
        "403: <div><div>gateway</div>\n402 private-marker\n</div>",
        "403: <html><script>let end = '</html>';</script>\nprivate-marker\n</html>",
        "403: <body>\n<div>private</div>\n</body >",
    ] {
        assert_eq!(
            diagnostics(&format!("before\n{page}\nafter")),
            "before\na proxy returned a page\nafter",
            "{page}"
        );
    }
    for line in [
        "403: model <x> is unavailable",
        "403 Forbidden for model <x>",
    ] {
        assert_eq!(diagnostics(line), line);
    }
    assert_eq!(
        diagnostics("403: <html>\nprivate-marker"),
        "a proxy returned a page\n"
    );
}
