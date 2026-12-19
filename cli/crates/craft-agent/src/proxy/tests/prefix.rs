use std::time::{Duration, Instant};

use super::super::{http_status, reply, reply_text, scan, space, status};
use super::clean;

fn reference_standalone(before: &str) -> bool {
    let line = before.rsplit(['\r', '\n']).next().unwrap_or_default();
    let prefix = line.trim_matches(space);
    let bare = prefix.strip_suffix(':').unwrap_or(prefix).len() == 3 && status(prefix);
    let http = http_status(prefix) && !prefix.contains(['{', '"']);
    prefix.is_empty() || bare || http
}

fn reference_boundary(text: &str) -> Option<usize> {
    let trimmed = text.trim_end_matches(space);
    for (start, _) in trimmed.match_indices("<!--") {
        let (head, tail) = trimmed.split_at(start);
        if reference_standalone(head) && scan::comments(tail) == tail.len() {
            return Some(start);
        }
    }
    reference_standalone(text).then_some(text.len())
}

#[test]
fn prefix_automaton_matches_reference_oracle_across_comment_and_status_combinations() {
    let tokens = [
        "403",
        "http/1.1 502 ",
        "x",
        " ",
        "\n",
        "\r",
        "\u{feff}",
        "{",
        "\"",
        "<!--",
        "<!-->",
        "<!--->",
        "<!--!>",
        "<!---!>",
        "-->",
        "--!>",
    ];
    let mut buf = String::new();
    for &a in &tokens {
        for &b in &tokens {
            for &c in &tokens {
                buf.clear();
                buf.push_str(a);
                buf.push_str(b);
                buf.push_str(c);
                let mut prefix = scan::Prefix::new(0);
                for (at, _) in buf.match_indices('<') {
                    assert_eq!(
                        prefix.boundary(&buf, at, None),
                        reference_boundary(buf.split_at(at).0),
                        "{buf:?} @ {at}"
                    );
                }
                assert_eq!(
                    prefix.boundary(&buf, buf.len(), None),
                    reference_boundary(&buf),
                    "{buf:?}"
                );
            }
        }
    }
    // Focused 4-token chains around nested bang-prefixed comments and closers.
    let nested = [
        "403", "x", "\n", " ", "<!--", "<!-->", "<!--->", "<!--!>", "<!---!>", "-->", "--!>",
    ];
    for &a in &nested {
        for &b in &nested {
            for &c in &nested {
                for &d in &nested {
                    buf.clear();
                    buf.push_str(a);
                    buf.push_str(b);
                    buf.push_str(c);
                    buf.push_str(d);
                    let mut prefix = scan::Prefix::new(0);
                    for (at, _) in buf.match_indices('<') {
                        assert_eq!(
                            prefix.boundary(&buf, at, None),
                            reference_boundary(buf.split_at(at).0),
                            "{buf:?} @ {at}"
                        );
                    }
                    assert_eq!(
                        prefix.boundary(&buf, buf.len(), None),
                        reference_boundary(&buf),
                        "{buf:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn bang_prefixed_inner_comments_and_chains_keep_the_earliest_standalone_prefix() {
    let chained = "<!--\n<!--!>x\n<!--!><!-- -->";
    assert_eq!(
        scan::Prefix::new(0).boundary(chained, chained.len(), None),
        Some(5)
    );
    for (input, kept) in [
        (
            "403<!-- a\n403<!--!> b --><html>inside</html>",
            "403<!-- a\n",
        ),
        (
            "403<!-- a\n403<!---!> b --><html>inside</html>",
            "403<!-- a\n",
        ),
        (
            "403<!-- a\n403<!--!> b <html> --><html>inside</html>",
            "403<!-- a\n",
        ),
        (
            "403<!-- a\n403<!---!> b <html> --><html>inside</html>",
            "403<!-- a\n",
        ),
        (
            "403<!-- a\n403<!--!> b\n403<!--!><!-- c --><html>inside</html>",
            "403<!-- a\n",
        ),
        (
            "403<!-- a\n403<!--!> b\n403<!--!><!-- c <!--><html>inside</html>",
            "403<!-- a\n",
        ),
        (
            "403<!-- a\n403<!--!> b <html> --> <!--\n<html> -->\n<html>inside</html>",
            "403<!-- a\n",
        ),
        (
            "403<!-- a\n403<!--!> b <!-- <html> --><html>inside</html>",
            "403<!-- a\n",
        ),
        ("x<!-- a\n403<!--!> b --><html>inside</html>", "x<!-- a\n"),
        ("x<!-- a\n403<!---!> b --><html>inside</html>", "x<!-- a\n"),
        ("403<!-- a\n403<!--!> <!-- b --><html>inside</html>", ""),
        ("403<!-- a\n403<!--!> <!--><html>inside</html>", ""),
        ("403<!-- a\n403<!--!> <!---><html>inside</html>", ""),
        ("403<!-- a\n403<!--!> <!--!> b --><html>inside</html>", ""),
        (
            "403<!-- a\n403<!--!> <!--!><html>inside</html>",
            "403<!-- a\n",
        ),
        ("403<!-- a --> <!--!> b --><html>inside</html>", ""),
        ("403<!-- a --> <!---><html>inside</html>", ""),
        ("\u{feff}HTTP/1.1 502<html>inside</html>", ""),
        ("HTTP/1.1  502<html>inside</html>", ""),
        ("HTTP/1.1 502  Bad<html>inside</html>", ""),
    ] {
        assert_eq!(clean(input), kept, "{input:?}");
    }
    for input in [
        "403<!-- a\n403<!----!> b --><html>inside</html>",
        "403<!-- a\n403<!--> b --><html>inside</html>",
        "403<!-- a\n403<!---> b --><html>inside</html>",
        "403<!-- a <!--!> b --><html>inside</html>",
        "403<!-- a\n-->403<html>inside</html>",
        "<!-- a -->403<html>inside</html>",
        "HTTP/1.1 <!-- a -->502<html>inside</html>",
        "HTTP/1.1 \u{feff}502<html>inside</html>",
        "HTTP/1.1 502 <html<!-- <html> -->\n429",
    ] {
        assert_eq!(reply(input), None, "{input:?}");
    }
}

#[test]
fn commented_out_headers_and_unclosed_comments_preserve_framing_boundaries() {
    for (input, kept) in [
        (
            "HTTP/1.1 502\n\n<!-- a\n<!--!> b <html> --><html>inside</html>\n429",
            "429",
        ),
        (
            "HTTP/1.1 502\r\nContent-Type: text/html\r\n\r\n{blocked} <!-- <html> --><html>inside</html>\r\n429",
            "429",
        ),
        (
            "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n{blocked} <!-- b --> x <html>inside</html>\n429",
            "429",
        ),
        (
            "<!-- a\n<!--!>\nHTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n{blocked} <!-- b --> x <html>inside</html>\n429",
            "<!-- a\n<!--!>\n429",
        ),
        (
            "<!-- a\n<!--!>\nHTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=secret\nContent-Type: text/html\n\n<html>\n<!-- footer -->\n</html>\n429",
            "<!-- a\n<!--!>\n429",
        ),
        (
            "<!-- a\n<!--!>\nHTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n{blocked} <html>inside</html>\n429",
            "<!-- a\n<!--!>\n429",
        ),
        (
            "Prose <!-- a\n<!--!>\nHTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=secret\nContent-Type: text/html\n\n<html>\n<!-- footer -->\n</html>\n429",
            "Prose <!-- a\n<!--!>\n429",
        ),
        (
            "<!-- a -->\n<!-- unclosed\n<html>inside</html>\n429",
            "<!-- a -->\n<!-- unclosed\n429",
        ),
        (
            "<!-- a -->\n<!-- unclosed\nHTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n{blocked} <html>inside</html>\n429",
            "<!-- a -->\n<!-- unclosed\n429",
        ),
        (
            "<!-- unclosed\nHTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n{blocked} <html>inside</html>\n429",
            "<!-- unclosed\n429",
        ),
        (
            "<!-- a --><html>first</html>\nkeep\n<!-- unclosed\n<html>second</html>\n429",
            "keep\n<!-- unclosed\n429",
        ),
        ("<!-- a\n<html> --!>\n<html>inside</html>\n429", "429"),
        ("<!--!>\n<html> -->\n<html>inside</html>\n429", "429"),
        ("<!---!>\n<html> -->\n<html>inside</html>\n429", "429"),
        (
            "<!--\nHTTP/1.1 502 Bad Gateway\n\n-->\n{\"type\":\"message_end\",\"text\":\"ok\"}\n<html>proxy error</html>",
            "<!--\nHTTP/1.1 502 Bad Gateway\n\n-->\n{\"type\":\"message_end\",\"text\":\"ok\"}\n",
        ),
        (
            "<!--\nHTTP/1.1 502 Bad Gateway -->\n\n{\"type\":\"message_end\",\"text\":\"ok\"}\n<html>proxy error</html>",
            "<!--\nHTTP/1.1 502 Bad Gateway -->\n\n{\"type\":\"message_end\",\"text\":\"ok\"}\n",
        ),
        (
            "<html><script>\n<!--\n</script></html>\n<!-- gw --><html>second</html>\n429",
            "429",
        ),
        (
            "<html><script>\n403<!--\n</script></html>\n403<!-- gw --><html>second</html>\n429",
            "429",
        ),
    ] {
        assert_eq!(clean(input), kept, "{input:?}");
    }
    for input in [
        "<!-- a\n<html> --!>\n429",
        "<!--\nHTTP/1.1 502 Bad Gateway\n\n--> {\"type\":\"message_end\",\"text\":\"<html>source</html>\"}",
        "<!--\nHTTP/1.1 502 Bad Gateway\n\nx<!--!> b --><html>",
        "<!--!>\nHTTP/1.1 502 Bad Gateway\n\n--> {\"type\":\"message_end\",\"text\":\"<html>source</html>\"}",
        "<!---!>\nHTTP/1.1 502 Bad Gateway\n\n--> {\"type\":\"message_end\",\"text\":\"<html>source</html>\"}",
        "<!--\nHTTP/1.1 502 Bad Gateway -->\n\n{\"type\":\"message_end\",\"text\":\"<html>source</html>\"}",
        "<!--\nContent-Type: text/html -->\n\n{\"type\":\"message_end\",\"text\":\"<html>source</html>\"}",
        "<!--\nContent-Type: text/html <!-->\n\n{\"type\":\"message_end\",\"text\":\"<html>source</html>\"}",
        "502 Bad Gateway\n<!--\nprose\nX-Foo: bar -->\n\n{\"type\":\"message_end\",\"text\":\"<html>source</html>\"}",
    ] {
        assert_eq!(reply(input), None, "{input:?}");
    }
}

#[test]
fn prose_prefixed_comments_do_not_suppress_http_framing_or_headers() {
    for (input, kept) in [
        (
            "{\"type\":\"delta\",\"text\":\"HTML comments start with <!--\"}\nHTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=secret\nContent-Type: text/html\n\n{blocked} <html>\n<!-- cloudflare ray id -->\n</html>\n429",
            "{\"type\":\"delta\",\"text\":\"HTML comments start with <!--\"}\n429",
        ),
        (
            "{\"type\":\"delta\",\"text\":\"HTML comments start with <!--\"}\nHTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=secret\nContent-Type: text/html\n\nError <!-- ray-id -->\n<html><body>502</body></html>\n429",
            "{\"type\":\"delta\",\"text\":\"HTML comments start with <!--\"}\n429",
        ),
        (
            "{\"type\":\"delta\",\"text\":\"HTML comments start with <!--\"}\nHTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=secret\nContent-Type: text/html\n\nError <!-- ray-id -->\nproxy body\n<html><body>502</body></html>\n429",
            "{\"type\":\"delta\",\"text\":\"HTML comments start with <!--\"}\n429",
        ),
        (
            "{\"type\":\"delta\",\"text\":\"HTML comments start with <!--\"}\nHTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=secret\nContent-Type: text/html\n\n{blocked} <html>\n</html>\n{\"type\":\"delta\",\"text\":\"and end with -->\"}",
            "{\"type\":\"delta\",\"text\":\"HTML comments start with <!--\"}\n{\"type\":\"delta\",\"text\":\"and end with -->\"}",
        ),
        (
            "X-Note: <!--\nSet-Cookie: sid=secret\nContent-Type: text/html\n\n{blocked} <html>\n<!-- ray-id -->\n</html>",
            "",
        ),
        (
            "X-Note: <!--\nSet-Cookie: sid=secret\nContent-Type: text/html\n\nError <!-- ray-id -->\nproxy body\n<html><body>502</body></html>\n429",
            "429",
        ),
    ] {
        assert_eq!(clean(input), kept, "{input:?}");
    }
}

#[test]
fn adversarial_comment_and_markup_shapes_stay_linear() {
    let cases: [(&str, String, bool); 9] = [
        (
            "unclosed_opens_then_inline_html",
            format!("{}{}", "<!--\n".repeat(4_000), "x<html>\n".repeat(2_000)),
            false,
        ),
        (
            "single_long_jsonl_line_with_comments",
            format!("{{\"text\":\"{}\"}}", "<!-- payload ".repeat(10_000)),
            false,
        ),
        (
            "single_long_jsonl_line_with_closed_comments",
            format!("{{\"text\":\"{}\"}}", "<!-- a --> b ".repeat(10_000)),
            false,
        ),
        (
            "repeated_inline_comment_html_lines",
            "x<!-- a --><html>\n".repeat(4_000),
            false,
        ),
        (
            "single_line_chained_comments_after_prefix",
            format!("x{}<html>", "<!-- a -->".repeat(4_000)),
            false,
        ),
        (
            "many_unclosed_opens_closed_before_html",
            format!("{}--><html>\n", "<!--\n".repeat(4_000)),
            true,
        ),
        (
            "multiline_unstandalone_comment_chain",
            format!("x<!--\n{}", "--> <!--\n".repeat(4_000)),
            false,
        ),
        (
            "single_line_http_status_with_interleaved_comments",
            format!("HTTP/1.1 502 {}", "<!-- a --> x ".repeat(4_000)),
            false,
        ),
        (
            "single_line_leading_comments_without_page",
            format!("{}x", "<!-- a -->".repeat(4_000)),
            false,
        ),
    ];
    let limit = Duration::from_secs(2);
    for (name, input, expects_page) in cases {
        let start = Instant::now();
        let got = reply(&input);
        let elapsed = start.elapsed();
        assert_eq!(got.is_some(), expects_page, "{name}");
        assert!(elapsed < limit, "{name} took {elapsed:?}");
        let start = Instant::now();
        let got = reply_text(&input);
        let elapsed = start.elapsed();
        assert_eq!(got.is_some(), expects_page, "{name} (reply_text)");
        assert!(elapsed < limit, "{name} (reply_text) took {elapsed:?}");
    }
    let tail_page = format!("{}<!-- b --><html>x</html>", "x<!-- a -->\n".repeat(4_000));
    let expected = "x<!-- a -->\n".repeat(4_000);
    let start = Instant::now();
    assert_eq!(reply(&tail_page).as_deref(), Some(expected.as_str()));
    assert!(start.elapsed() < limit);
}
