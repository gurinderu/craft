use super::{LOGIN_REQUIRED, LoginWatch};

const PROMPT: &str = "Authentication required. Please visit the URL to log in:\n";
const WAITING: &str = "Waiting for authentication (timeout 60s)...\n";

fn watch_all(chunks: &[&[u8]]) -> Option<&'static str> {
    let mut watch = LoginWatch::default();
    for chunk in chunks {
        if let Some(reason) = watch.push(chunk) {
            return Some(reason);
        }
    }
    None
}

#[test]
fn first_non_empty_column_0_login_prompts_abort() {
    assert_eq!(watch_all(&[PROMPT.as_bytes()]), Some(LOGIN_REQUIRED));
    assert_eq!(
        watch_all(&[format!("\u{feff}{}", PROMPT.to_ascii_uppercase()).as_bytes()]),
        Some(LOGIN_REQUIRED)
    );
    assert_eq!(watch_all(&[WAITING.as_bytes()]), Some(LOGIN_REQUIRED));
    assert_eq!(
        watch_all(&[b"Authentication required. Please visit the URL to log in:\r"]),
        Some(LOGIN_REQUIRED)
    );
    assert_eq!(
        watch_all(&[format!("\n  \t\r\n\u{feff}\n{PROMPT}").as_bytes()]),
        Some(LOGIN_REQUIRED)
    );
    assert_eq!(
        watch_all(&[
            b"\xef\xbb",
            b"\xbf  \nAuth",
            b"entication required. Please visit the URL to log in:\n"
        ]),
        Some(LOGIN_REQUIRED)
    );
    assert_eq!(
        watch_all(&[
            b"\xef\xbb",
            b"\xbfAuthentication required. Please visit the URL to log in:\n"
        ]),
        Some(LOGIN_REQUIRED)
    );
}

#[test]
fn indented_partial_and_unterminated_lines_never_abort() {
    for line in [
        format!(" {PROMPT}"),
        format!("\t{PROMPT}"),
        format!("\u{feff} {PROMPT}"),
        format!("  {WAITING}"),
        "Authentication required. Please visit:\n".to_owned(),
        "Waiting for authentication\n".to_owned(),
        "Authentication required. Please visit the URL to log in:".to_owned(),
    ] {
        assert_eq!(watch_all(&[line.as_bytes()]), None, "{line:?}");
    }
}

#[test]
fn any_non_prompt_first_line_disables_watching_and_clears_pending() {
    for prefix in [
        "<error>\n",
        "403 <html>\n",
        "<?xml version=\"1.0\"?>\n",
        "<!-- comment -->\n",
        "<br>\n",
        "<script>\n",
        "Allow mcp-1.echo(\n",
        "Tool requires approval:\n",
        "loading\r",
        "<html>proxy</html>\n",
    ] {
        let mut watch = LoginWatch::default();
        assert_eq!(
            watch.push(format!("{prefix}{PROMPT}trailing").as_bytes()),
            None,
            "{prefix:?}"
        );
        assert!(watch.done, "{prefix:?}");
        assert!(watch.pending.is_empty(), "{prefix:?}");
        assert_eq!(watch.push(PROMPT.as_bytes()), None, "{prefix:?}");
        assert!(watch.pending.is_empty(), "{prefix:?}");
    }
}

#[test]
fn chunked_non_prompt_first_line_ignores_later_chunks_and_clears_pending() {
    let mut watch = LoginWatch::default();
    assert_eq!(watch.push(b"proxy "), None);
    assert!(!watch.done);
    assert!(!watch.pending.is_empty());
    assert_eq!(watch.push(b"notice\ntrailing"), None);
    assert!(watch.done);
    assert!(watch.pending.is_empty());
    assert_eq!(watch.push(PROMPT.as_bytes()), None);
    assert!(watch.pending.is_empty());
}
