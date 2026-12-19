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
fn column_0_login_prompts_abort_including_bom_case_cr_and_chunks() {
    assert_eq!(watch_all(&[PROMPT.as_bytes()]), Some(LOGIN_REQUIRED));
    assert_eq!(
        watch_all(&[format!("\u{feff}{}", PROMPT.to_ascii_uppercase()).as_bytes()]),
        Some(LOGIN_REQUIRED)
    );
    assert_eq!(watch_all(&[WAITING.as_bytes()]), Some(LOGIN_REQUIRED));
    assert_eq!(
        watch_all(&[format!("loading\r{PROMPT}").as_bytes()]),
        Some(LOGIN_REQUIRED)
    );
    assert_eq!(
        watch_all(&[
            b"Auth",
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
    assert_eq!(
        watch_all(&[b"Authentication required. Please visit the URL to log in:\r"]),
        Some(LOGIN_REQUIRED)
    );
}

#[test]
fn indented_partial_and_unterminated_lines_never_abort() {
    for line in [
        format!(" {PROMPT}"),
        format!("\t{PROMPT}"),
        format!("  {WAITING}"),
        "Authentication required. Please visit:\n".to_owned(),
        "Waiting for authentication\n".to_owned(),
        "Authentication required. Please visit the URL to log in:".to_owned(),
    ] {
        assert_eq!(watch_all(&[line.as_bytes()]), None, "{line:?}");
    }
}

#[test]
fn open_markup_suppresses_until_closed() {
    // Chunked paired tag: neither chunk aborts while <error> is open; prompt after </error> does.
    let mut watch = LoginWatch::default();
    assert_eq!(watch.push(format!("<error>\n{PROMPT}").as_bytes()), None);
    assert_eq!(watch.push(b"</error>\n"), None);
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));

    // Nested same-name tags track depth, self-closing inside does not bump depth.
    assert_eq!(
        watch_all(&[format!("<error><error>x</error>\n{PROMPT}</error>\n").as_bytes()]),
        None
    );
    let mut watch = LoginWatch::default();
    assert_eq!(
        watch.push(format!("<error><error/>\n{PROMPT}</error>\n").as_bytes()),
        None
    );
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));

    // Leading whitespace or BOM before an opening tag still opens markup.
    assert_eq!(
        watch_all(&[format!("\u{feff}<error>\n{PROMPT}</error>\n").as_bytes()]),
        None
    );
    assert_eq!(
        watch_all(&[format!("  <error>\n{PROMPT}</error>\n").as_bytes()]),
        None
    );

    // Closing tags and attributes advance pos to exact tag end so adjacent tags still open.
    assert_eq!(
        watch_all(&[format!("<div id=\"a\"></div><error>\n{PROMPT}</error>\n").as_bytes()]),
        None
    );

    // Straggling closing tag or self-closing tag at top level does not open a block.
    assert_eq!(
        watch_all(&[format!("<div/>\n{PROMPT}").as_bytes()]),
        Some(LOGIN_REQUIRED)
    );
    assert_eq!(
        watch_all(&[format!("</div>\n{PROMPT}").as_bytes()]),
        Some(LOGIN_REQUIRED)
    );
    // Unclosed tag spanning lines without '>' still opens.
    assert_eq!(
        watch_all(&[format!("<error\n{PROMPT}</error>\n").as_bytes()]),
        None
    );
}

#[test]
fn comments_and_status_prefixes_handle_markup_boundaries() {
    // Multiline comment suppresses until -->, and resumes scanning tags after --> on the same line.
    let mut watch = LoginWatch::default();
    assert_eq!(watch.push(format!("<!--\n{PROMPT}-->\n").as_bytes()), None);
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));
    assert_eq!(
        watch_all(&[format!("<!--\n--><error>\n{PROMPT}</error>\n").as_bytes()]),
        None
    );

    // Single-line comment skips embedded tags and closes immediately, allowing a following tag or prompt.
    assert_eq!(
        watch_all(&[format!("<!-- <error> -->\n{PROMPT}").as_bytes()]),
        Some(LOGIN_REQUIRED)
    );
    assert_eq!(
        watch_all(&[format!("<!-- note --><error>\n{PROMPT}</error>\n").as_bytes()]),
        None
    );

    // Status and colon prefixes open markup.
    assert_eq!(
        watch_all(&[format!("403 Forbidden <html>\n{PROMPT}</html>\n").as_bytes()]),
        None
    );
    assert_eq!(
        watch_all(&[format!("403: <error>\n{PROMPT}</error>\n").as_bytes()]),
        None
    );
    // Non-tag '<' inside an open tag does not break tracking.
    let mut watch = LoginWatch::default();
    assert_eq!(
        watch.push(format!("<error>\na < b\n{PROMPT}</error>\n").as_bytes()),
        None
    );
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));
}

#[test]
fn doctype_transitions_handle_html_and_body_boundaries() {
    // Doctype -> html -> close -> prompt; self-closing <html/> does not open Tag.
    let mut watch = LoginWatch::default();
    assert_eq!(
        watch.push(
            format!("<!doctype html>\n< 1\n<html/>\n{PROMPT}<html>\n{PROMPT}</html>\n").as_bytes()
        ),
        None
    );
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));

    // Doctype -> body closed by </html>, but NOT by <html>, </p>, nested <body>, or non-body root.
    let mut watch = LoginWatch::default();
    assert_eq!(
        watch.push(format!("<!doctype html><body>\n{PROMPT}</html>\n").as_bytes()),
        None
    );
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));
    assert_eq!(
        watch_all(&[format!("<!doctype html><body>\n</p>\n{PROMPT}</html>\n").as_bytes()]),
        None
    );
    assert_eq!(
        watch_all(&[format!("<!doctype html><body>\n<html>\n{PROMPT}</body>\n").as_bytes()]),
        None
    );
    assert_eq!(
        watch_all(&[
            format!("<!doctype html><body><body>\n</html>\n{PROMPT}</body></body>\n").as_bytes()
        ]),
        None
    );
    assert_eq!(
        watch_all(&[format!("<error>\n</html>\n{PROMPT}</error>\n").as_bytes()]),
        None
    );

    // Doctype closed directly by </html>.
    let mut watch = LoginWatch::default();
    assert_eq!(
        watch.push(format!("<!doctype html>\n{PROMPT}</html>\n").as_bytes()),
        None
    );
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));
}

#[test]
fn non_markup_angle_brackets_do_not_suppress_real_prompts() {
    for prefix in [
        "echo '<div>'\n",
        "403 Forbidden for model <x>\n",
        "403 Forbidden for model <vendor/model>\n",
        "model <x>\n",
        "<vendor/model>\n",
        "< 5\n",
        "<foo <bar>\n",
        "</!doctype>\n",
    ] {
        assert_eq!(
            watch_all(&[format!("{prefix}{PROMPT}").as_bytes()]),
            Some(LOGIN_REQUIRED),
            "{prefix:?}"
        );
    }
}

#[test]
fn open_approval_calls_suppress_until_closed() {
    // Column-0 and indented lines inside an approval call do not abort; after )?, prompts do.
    let mut watch = LoginWatch::default();
    assert_eq!(
        watch.push(format!("Allow mcp-1.echo(\n{PROMPT})?\n").as_bytes()),
        None
    );
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));

    let mut watch = LoginWatch::default();
    assert_eq!(
        watch.push(format!("Allow mcp-1.echo(\n  {PROMPT})?\n").as_bytes()),
        None
    );
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));

    // Nested parens, quoted parens, and escaped quotes stay inside the call until the outer ')'.
    let mut watch = LoginWatch::default();
    assert_eq!(
        watch.push(format!("Allow mcp-1.echo(nested(\"a\\\")\"), 'b)'\n{PROMPT}").as_bytes()),
        None
    );
    assert_eq!(watch.push(b")?\n"), None);
    assert_eq!(watch.push(PROMPT.as_bytes()), Some(LOGIN_REQUIRED));

    // Two calls on one line: the first closes, the second opens and suppresses the next line.
    assert_eq!(
        watch_all(&[format!("Allow mcp-1.echo(x) Allow mcp-1.echo(\n{PROMPT})?\n").as_bytes()]),
        None
    );

    // Trailing backslash before newline does not escape the next line's closing paren.
    assert_eq!(
        watch_all(&[format!("Allow mcp-1.echo(\\\n)\n{PROMPT}").as_bytes()]),
        Some(LOGIN_REQUIRED)
    );

    // Unrelated parens do not suppress.
    assert_eq!(
        watch_all(&[format!("info (note\n{PROMPT}").as_bytes()]),
        Some(LOGIN_REQUIRED)
    );
}
