use super::diagnostics;

const PAGE: &str = "a proxy returned a page\n";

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
    assert_eq!(
        diagnostics(&format!("{before}<html>gateway</html>")),
        format!("{before}{PAGE}")
    );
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
