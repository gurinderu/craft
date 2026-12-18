use super::diagnostics;

const PAGE: &str = "a proxy returned a page\n";

#[test]
fn shared_response_boundaries_preserve_the_host_on_both_sides() {
    let server = "403 Forbidden\nServer: nginx\nDate: Wed, 16 Dec 2026 10:00:00 GMT\n";
    let cookie = "HTTP/1.1 502 Bad Gateway\nSet-Cookie: session=private-marker\n\n";
    for (before, frame) in [
        ("Error: model unavailable\n", server.to_owned()),
        (
            "Error: model unavailable\n",
            "Content-Type: text/html\n".to_owned(),
        ),
        ("", format!("{server}\n")),
        (
            "402: Insufficient Balance\n\n",
            "Content-Type: text/html\n\n".to_owned(),
        ),
        ("", format!("{cookie}403 Forbidden\n")),
        ("", format!("{cookie}403: ")),
    ] {
        let input = format!("{before}{frame}<html>private-marker</html>\n429: slow down");
        assert_eq!(diagnostics(&input), format!("{before}{PAGE}429: slow down"));
    }
}

#[test]
fn shared_document_end_respects_nested_roots_and_closing_suffixes() {
    check_pages(&[
        "<!DOCTYPE html><body>denied</html>",
        "<!DOCTYPE html><body><p>denied</html>",
        "<body>denied</html>, url: https://proxy.example",
        "<html>x</html> (HTTP 503)",
        "<html>x</html><html>\nprivate-marker\n</html>",
        "<!doctype html><body><html>nested</html>\nprivate-marker\n</body>",
        "<!doctype html><body><html><html>nested</html></html>\nprivate-marker\n</html>",
        "<!doctype html><body><body>x</body>\nprivate-marker\n</html>",
        "<!doctype html><body><body>x</html>\nprivate-marker\n</body></body>",
        "<html><html>nested</html>\nprivate-marker\n</html>",
        "<gateway>denied</gateway> (HTTP 503)",
        "<?xml version='1.0'?><gateway>denied</gateway>",
        "<?xml version='1.0'?><body>denied</html>",
    ]);
}

#[test]
fn comment_run_stays_in_the_page() {
    let comments = "<!--a-->".repeat(10_000);
    let input = format!("<html>x</html>{comments}<!--\n402\n-->\nconnection lost");
    assert_eq!(diagnostics(&input), format!("{PAGE}connection lost"));
}

#[test]
fn raw_fragments_end_once_but_head_elements_need_a_document_end() {
    check_pages(&[
        "403: <textarea>denied</textarea>",
        "<html5/>",
        "<iframe>denied</iframe>",
        "<xmp>denied</xmp>",
        "<noembed>denied</noembed>",
        "<noframes>denied</noframes>",
    ]);
    for tag in ["title", "script", "style"] {
        let page = format!("<{tag}>x</{tag}>\n402 private-marker");
        assert_eq!(diagnostics(&page), PAGE);
        check_pages(&[&format!("{page}</html>")]);
    }
}

#[test]
fn comments_attach_only_to_an_immediately_following_root() {
    check_pages(&[
        "<!-- gateway -->",
        "<!-- a -->\r\n<!-- b -->\n<html>private-marker</html>",
        "403: <!-- gateway -->\n <body>private-marker</body>",
    ]);
    for host in [
        "Tool requires approval for read_file",
        "402 Payment Required",
    ] {
        let input = format!("<html>x</html>\n<!-- gateway -->\n{host}\nother\n<html>x</html>");
        assert_eq!(
            diagnostics(&input),
            format!("{PAGE}{PAGE}{host}\nother\n{PAGE}")
        );
    }
    assert_eq!(
        diagnostics("<!-- a -->\n<x>\n402"),
        format!("{PAGE}<x>\n402")
    );
    assert_eq!(
        diagnostics("<!-- a -->  \r\n<x>\n402"),
        format!("{PAGE}<x>\n402")
    );
}

#[test]
fn paired_fragments_hide_the_whole_outer_message() {
    check_pages(&[
        "403: <gateway>\n402 Payment Required\n</gateway>",
        "<Span>\rprivate-marker\r</sPaN >",
        "<gateway><error>private-marker</error>\n402 private-marker\n</gateway>",
        "<gateway><gateway>x</gateway>\n402 private-marker\n</gateway>",
        "<gateway><gateway id='x'/>\n402 private-marker\n</gateway>",
        "<gateway><script/>`</gateway>\nprivate-marker`</script></gateway><script/>",
        "<gateway>x</gateway><?xml version='1.0'?>",
        "<gateway>x</gateway><panel url = />\nprivate-marker\n</panel>",
        "<gateway>\n<span>private-marker</span>\n</gateway>",
        "<gateway >\nprivate-marker\n</gateway >",
    ]);
    let tail = "<gateway>\n402 Payment Required";
    assert_eq!(
        diagnostics(&format!("<gateway>x</gateway>\r\n{tail}")),
        format!("{PAGE}{tail}")
    );
    for next in ["<gateway>x</gateway>", "<gateway id='a'>x</gateway>"] {
        assert_eq!(
            diagnostics(&format!("{tail}\nother\n{next}")),
            format!("{tail}\nother\n{PAGE}")
        );
    }
    let non_tag = "<123>\n402\n</123>";
    assert_eq!(diagnostics(non_tag), non_tag);
    let path = "<gateway/model>\n402\n</gateway>";
    assert_eq!(diagnostics(path), path);
}

#[test]
fn a_slash_in_an_unquoted_value_does_not_close_the_root() {
    check_pages(&[
        "<html data-url=https://proxy.example/>\n402 Payment Required\n</html>",
        "<html/>\n402 private-marker\n</html>",
        "<body />\n402 private-marker\n</body>",
        "<gateway url = https://proxy.example/>\n402 private-marker\n</gateway>",
        "<gateway url=https://proxy.example/ />",
        "<gateway url='https://proxy.example/'/>",
        "<gateway url = 'https://proxy.example/'/>",
    ]);
}

#[test]
fn a_model_name_does_not_start_a_page_or_hide_a_later_opener() {
    let mut failures = Vec::new();
    for model in ["x", "main", "title", "main/model", "html", "script"] {
        let refusal = format!("403 Forbidden for model <{model}>");
        let input = format!("{refusal}\n402 Payment Required");
        if diagnostics(&input) != input
            || diagnostics(&format!("{refusal}\n<html>x</html>")) != format!("{refusal}\n{PAGE}")
            || diagnostics(&format!("{refusal}: <html>private-marker</html>")) != PAGE
        {
            failures.push(model);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    check_pages(&["403 Forbidden for model <main id='x'>private-marker</main>"]);
}

#[test]
fn colon_qualified_model_names_do_not_start_a_page_while_self_closing_tags_do() {
    let mut failures = Vec::new();
    for model in [
        "google:gemini-2.5-pro",
        "vendor:org/model:v1",
        "main:v1",
        "html:v1",
    ] {
        let refusal = format!("403 Forbidden for model <{model}>");
        let paired = format!("{refusal}\n</{model}>");
        let unavailable = format!("403: model <{model}> is unavailable\n</{model}>");
        let with_after = format!("{refusal}\n402 Payment Required");
        if diagnostics(&with_after) != with_after
            || diagnostics(&paired) != paired
            || diagnostics(&unavailable) != unavailable
            || diagnostics(&format!("{refusal}\n<html>x</html>")) != format!("{refusal}\n{PAGE}")
            || diagnostics(&format!("{refusal}: <html>private-marker</html>")) != PAGE
        {
            failures.push(model);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    check_pages(&["403: <foo:bar/>", "403 Forbidden for model <foo:bar/>"]);
}

#[test]
fn inline_command_markup_never_swallows_an_approval_notice() {
    let mut failures = Vec::new();
    for command in [
        "Tool requires approval for echo '<div>'",
        "Tool requires approval for echo \"<html>\"",
        "Tool requires approval for echo <div>",
        "echo '<div>'",
        "Allow run_command(echo '<gateway/>')?",
    ] {
        let input = format!("{command}\nTool requires approval for read_file");
        if diagnostics(&input) != input {
            failures.push(command);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    check_pages(&["403: <html>Tool requires approval for echo '<div>'</html>"]);
}

fn check_pages(pages: &[&str]) {
    let failed: Vec<_> = pages
        .iter()
        .filter(|page| {
            diagnostics(&format!("before\n{page}\n402 Payment Required"))
                != format!("before\n{PAGE}402 Payment Required")
        })
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn comments_cannot_close_a_document() {
    check_pages(&[
        "403: <html>\n<!-- </html>\n402: private-marker\n-->\n</html>",
        "<!-- header -->\n<html><!--\n</html>\nprivate-marker\n--></html>",
    ]);
}

#[test]
fn raw_text_and_quoted_attributes_cannot_close_a_document() {
    check_pages(&[
        "<html><SCRIPT>let end = `</html>\n402: private-marker`;</script></html>",
        "<html><style>/* </html>\n402: private-marker */</style></html>",
        "<html><textarea></html>\n402: private-marker</textarea></html>",
        "<html><div data-a='x> </html>\n402: private-marker'></div></html>",
        "<html><div data-a='> </html>\n402: private-marker'></div></html>",
        "<body><b title=\"</body>\n402: private-marker\">x</b></body>",
    ]);
}

#[test]
fn truncated_and_rootless_pages_do_not_release_their_text() {
    for page in [
        "403: <title>Forbidden</title>\nprivate-marker\n<p>Denied</p>",
        "403: \u{feff}<head>Denied</head>\n402: private-marker",
        "403: <html>\nprivate-marker",
        "<title>x</title>\n<p>Denied</p>\n402: private-marker",
        "<!DOCTYPE html>\n<title>x</title>\n402: private-marker",
        "<html><!-- </html>\n402: private-marker",
        "<html><script> `</html>\n402: private-marker",
        "<html><span title='</html>\n402: private-marker",
        "<html>\n</html\n402: private-marker",
        "<html>denied</html><!--\n402: private-marker",
    ] {
        assert_eq!(diagnostics(page), PAGE, "{page}");
    }
}

#[test]
fn a_document_can_end_after_an_implicit_opening_or_before_a_comment() {
    check_pages(&[
        "403: <html>denied</html><!-- gateway -->",
        "<body>denied</body> <!-- gateway\n--><!-- tail -->",
        "<!DOCTYPE html><body>denied</body></html><!-- gateway -->",
        "<html>2<3</html>",
        "<title>Forbidden</title>\nprivate-marker\n<p>Denied</p></html>",
        "<head>Denied</head>\nprivate-marker\n<body>Denied</body>",
    ]);
}

#[test]
fn later_openers_are_visible_after_angle_bracketed_identifiers() {
    check_pages(&[
        "upstream <gateway>: <html>Insufficient Balance private-marker</html>",
        "403 Forbidden for model <x>: <html>private-marker</html>",
        "403: <gateway/>",
        "403: <gateway key='abc'>error</gateway>",
        "403: <gateway>error</gateway>",
        "<?xml version='1.0'?><html>denied</html>",
    ]);
}

#[test]
fn identifiers_and_comparisons_are_not_pages() {
    for line in [
        "400 Bad Request: max_tokens must be < 8192",
        "400 Bad Request: x<8192",
        "403: model <x> is unavailable",
        "403 Forbidden for model <x>",
        "403 Forbidden for deployment <gateway>",
        "upstream <gateway>",
        "<x>",
    ] {
        let input = format!("{line}\n402 Payment Required");
        assert_eq!(diagnostics(&input), input);
    }
}

#[test]
fn page_status_may_have_an_unversioned_http_prefix() {
    check_pages(&[
        "HTTP 429 Too Many Requests\n<html>denied</html>",
        "HTTP 403 Forbidden: Authentication required\n<html>denied</html>",
        "HTTP\t403 Forbidden\n<html>denied</html>",
    ]);
}

#[test]
fn response_fields_accept_the_entire_http_token_grammar() {
    check_pages(&[
        "HTTP/1.1 403 Forbidden\r\nSet-Cookie: session=private-marker\r\nX_Trace: abc\r\n\r\n<html>Denied</html>",
        "HTTP 429\nSet-Cookie: private-marker\n1!#$%&'*+-.^_`|~: abc\n\n<html>Denied</html>",
        "HTTP 429\nSet-Cookie: private-marker\nLink: <https://x/?a=b>\n\n<html>Denied</html>",
        "HTTP 429\nSet-Cookie: private-marker\n\nupstream <gateway>: <html>denied</html>",
        "429 Too Many Requests\nX_Trace: abc\nSet-Cookie: private-marker\n\n<html>Denied</html>",
    ]);
}

#[test]
fn ordinary_labels_end_a_pending_unframed_status() {
    let before = "402 Payment Required\nWarning: falling back to proxy\n";
    for separator in ["", "\n"] {
        assert_eq!(
            diagnostics(&format!("{before}{separator}<html>gateway</html>")),
            format!("{before}{separator}{PAGE}")
        );
    }
}

#[test]
fn a_standalone_status_starts_a_new_response_before_the_document() {
    let before = "HTTP 402 Payment Required\n";
    assert_eq!(
        diagnostics(&format!("{before}403:\n<html>denied</html>")),
        format!("{before}{PAGE}")
    );
}

#[test]
fn confirmed_fields_belong_to_the_page_even_without_a_status_or_separator() {
    check_pages(&[
        "429 Too Many Requests\nRetry-After: 120\n<html>gateway</html>",
        "X-Trace: private-marker\nContent-Type: text/html\n\n<html>Denied</html>",
    ]);
}

#[test]
fn cookies_are_private_even_when_no_document_arrives() {
    let headers = "HTTP/1.1 502 Bad Gateway\r\nSet-Cookie: session=private-marker";
    let leaked: Vec<_> = [
        format!("{headers}\r\n\r\nGateway unavailable"),
        format!("{headers}\r\n\r\n<ht"),
        headers.to_owned(),
        format!("upstream <gateway>\n{headers}"),
    ]
    .into_iter()
    .filter(|message| diagnostics(message).contains("private-marker"))
    .collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}

#[test]
fn body_text_before_markup_is_part_of_the_proxy_response() {
    check_pages(&[
        "HTTP/1.1 502 Bad Gateway\r\nSet-Cookie: session=private-marker\r\n\r\nGateway error\r\n<html>failure</html>",
        "HTTP 502 Bad Gateway\nContent-Type: text/html\n\nInsufficient Balance\n<html>failure</html>",
        "HTTP 502 Bad Gateway\nContent-Type: text/html\n\nToo Many Requests\n<html>failure</html>",
    ]);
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

#[test]
fn markup_bodies_replace_their_status_and_only_their_own_lines() {
    check_pages(&[
        "403: <body>gateway denied the request</body>",
        "403 \n <h1>Denied</h1>",
        "403<gateway/>",
        "403 Forbidden: <html>denied</html>",
        "403 Forbidden: <body>gateway denied the request</body>",
        "403: \u{feff}<head>Denied</head></html>",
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
    ]);
    assert_eq!(diagnostics("403:<title>Forbidden</title>"), PAGE);
}
