use super::{clean, reply};

#[test]
fn a_field_block_starts_before_its_first_known_header() {
    for key in ["X-Trace", "X_Trace", "1!#$%&'*+-.^_`|~"] {
        let input = format!(
            "before\n{key}: private-marker\nContent-Type: text/html\n\n<html>denied</html>\nafter"
        );
        assert_eq!(clean(&input), "before\nafter");
    }
}

#[test]
fn a_blank_line_separates_a_bare_refusal_from_a_field_block() {
    let input = "402: Insufficient Balance\n\nContent-Type: text/html\n\n<html>denied</html>";
    assert_eq!(clean(input), "402: Insufficient Balance\n\n");
}

#[test]
fn a_bare_status_and_fields_belong_to_the_page_even_without_content_type() {
    let server = "Server: nginx\nDate: Wed, 16 Dec 2026 10:00:00 GMT\n";
    let id = "X-Request-ID: private-marker\n";
    let fields = [server.to_owned(), id.to_owned(), format!("{server}{id}")];
    assert_eq!(
        fields.map(|block| {
            ["", "\n"].map(|gap| clean(&format!("403 Forbidden\n{block}{gap}<html>denied</html>")))
        }),
        [["", ""]; 3]
    );
}

#[test]
fn numeric_fields_do_not_restart_a_confirmed_response() {
    let head = "HTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=private-marker\n";
    let fields = ["123: trace\n\n", "123: trace\n", "123: "];
    assert_eq!(
        fields.map(|field| clean(&format!("{head}{field}<html>denied</html>"))),
        ["", "", ""]
    );
}

#[test]
fn http_warnings_keep_the_response_together() {
    let stale = "Warning: 110 proxy \"Response is stale\"";
    let responses = [
        format!("HTTP/1.1 502 Bad Gateway\n{stale}\nX-Request-ID: private-marker\n\n"),
        format!("X-Trace: private-marker\n{stale}\nContent-Type: text/html\n\n"),
        format!("X-Trace: private-marker\n{stale}\n\nInsufficient Balance\n"),
        "HTTP/1.1 503 Service Unavailable\nWarning: 199 proxy \"upstream unavailable\"\n\
         X-Request-ID: private-marker\n\nInsufficient Balance\n"
            .to_owned(),
    ];
    assert_eq!(
        responses.map(|head| clean(&format!("{head}<html>denied</html>"))),
        [""; 4]
    );
}

#[test]
fn only_diagnostics_escape_a_confirmed_field_block() {
    let labels = [
        "Error: Model \"x\" not found.\n",
        "Warning: falling back to proxy\n",
        "Warning: 429 requests pending\n",
        "Warning: 11 proxy \"short code\"\n",
        "Warning: 1100 proxy \"long code\"\n",
        "Warning: abc proxy \"not a code\"\n",
        "Warning: 199 \"missing source\"\n",
        "Warning: 199 extra words \"diagnostic\"\n",
        "Warning: 199 proxy\"missing space\"\n",
        "Warning: 199 proxy \"unfinished\n",
        "Error: first\r\nWarning: second\r\n",
    ];
    let head = "HTTP 502 Bad Gateway\nServer: nginx\n";
    let page = "Content-Type: text/html\n\n<html>denied</html>";
    assert_eq!(
        labels.map(|label| clean(&format!("{head}{label}{page}"))),
        labels
    );
}

#[test]
fn labels_stop_at_the_body_and_keep_their_original_bytes() {
    let input = "до\nSet-Cookie: private-marker\n\tERROR: отказ\r\
                 Warning: 110 proxy \"stale\"\n\nError: private-marker\n<html>x</html>\nafter";
    assert_eq!(clean(input), "до\n\tERROR: отказ\r\nafter");
}

#[test]
fn a_quote_or_brace_before_markup_in_a_confirmed_body_belongs_to_the_page() {
    let head = "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n";
    let page = r#"<html><script>window.cfg={"challenge":true}</script></html>"#;
    for line in ["Upstream \"api\" failed: ", "{blocked} ", "{\"a\":\""] {
        let input = format!("before\n{head}{line}{page}\nafter");
        assert_eq!(clean(&input), "before\nafter", "{line}");
    }
    let words = "Upstream \"api\" failed: <html>x</html>";
    for head in [
        "",
        "403\n\n",
        "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n",
    ] {
        assert_eq!(reply(&format!("{head}{words}")), None, "{head}");
    }
    assert_eq!(reply(&format!("{head}{{\"a\":\"x\"}}")), None);
}
