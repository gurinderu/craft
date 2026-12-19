//! The decoded assistant text, read by one rule (realm `@nick/craft`, node #1012).

use crate::pi::answer::answer_of;
use crate::proxy::{reply as raw, reply_text as reply, space};

const ANSWER: &str = "```craft-answer\n{\"a\":\"real\"}\n```";

#[test]
fn the_models_words_with_an_answer_block_are_kept_whole() {
    for words in [
        "Here:\n```html\n<!DOCTYPE html>\n<html lang=\"en\">\n```",
        "Line 3 of the template:\n<html>\nis missing a lang attribute.",
        "Line 3 of the template:\n<html>",
        "Error: line 3 lacks a lang attribute:\n<html>",
        "The tag <html> is unclosed:\n<html>",
        "One:\n<html>\nTwo:\n<!doctype html>\n<body>",
        "```md\n    ```\n    <html>\n    ```\n```",
        "<!-- unclosed\n<html>",
        "<!-- note -->\nLine 3 of the template:\n<html>",
        "<!-- note -->\nLine 3: <!-- example -->\n<html>",
        "<html-parser> failed:\n<html>",
        "Example: <html>",
        "Example: <!-- gw --><html>",
        "Line 3: 502<html>",
        "Mention ```craft-answer inline.\nLine 3:\n<html>",
        "Words:\n```craft-answer\nnone\n```\nLine 3:\n<html>",
    ] {
        let input = format!("{words}\n{ANSWER}");
        assert_eq!(reply(&input), None, "{words}");
        assert!(answer_of(&input).is_some(), "{words}");
    }
    let unclosed = "Line 3 of the template:\n<html>\n```craft-answer\n{\"a\":\"</html>\"}\n";
    assert_eq!(reply(unclosed), None);
    assert_eq!(
        answer_of(unclosed).and_then(|o| o.get("a").cloned()),
        Some(serde_json::json!("</html>"))
    );
}

#[test]
fn text_that_opens_as_a_page_or_a_status_is_read_as_raw_output() {
    for input in [
        format!("<!DocType html>\n{ANSWER}"),
        format!("<html>\n{ANSWER}"),
        format!("\n\n<html>\n{ANSWER}"),
        format!("\u{feff}\n<html>\n{ANSWER}"),
        format!("<!-- gateway -->\n<html>\n{ANSWER}"),
        format!("\n\n<!-- gateway -->\n<html>\n{ANSWER}"),
        format!("\u{feff}<!-- gateway -->\n<html>\n{ANSWER}"),
        format!("<!-- a --> <!-- b -->\r\n<html>\n{ANSWER}"),
        format!("403: <html>\n{ANSWER}"),
        format!("502\n\n<html>\n{ANSWER}"),
        format!("<html>x</html>\n<html>\n{ANSWER}"),
    ] {
        let got = reply(&input);
        assert_eq!(got, raw(&input), "{input}");
        assert!(
            got.as_deref()
                .is_some_and(|kept| kept.trim_matches(space).is_empty()),
            "{input}: {got:?}"
        );
    }
}

#[test]
fn same_line_status_and_html_openings_are_read_as_raw_output() {
    let body = format!("\n{ANSWER}");
    for head in [
        "502<html>",
        "502<!DOCTYPE html>",
        "502\u{feff}<html>",
        "502\u{00a0}<html>",
        "HTTP/1.1 502<html>",
        "HTTP/1.1 502\u{feff}<html>",
        "HTTP/1.1 502\u{00a0}<html>",
        "403<!-- gw --><html>",
        "403\u{feff}<!-- gw --><html>",
        "HTTP/1.1 502<!-- gw --><html>",
        "403<!-- a <!-- b --><html>",
        "HTTP/1.1 502<!-- a <!-- b --><html>",
        "403<!-- a --><!-- b --><html>",
        "403<!-- a <!-- b --><!-- c --><html>",
        "403<!-- a --> <!-- b --><html>",
        "403<!-- <html> --><html>",
        "403<!--\ngw\n--><html>",
        "403<!-- gw -->\n<html>",
    ] {
        let input = format!("{head}{body}");
        let got = reply(&input);
        assert_eq!(got, raw(&input), "{head:?}");
        assert_eq!(got.as_deref(), Some(""), "{head:?}");
        assert_eq!(answer_of(got.as_deref().unwrap()), None, "{head:?}");
    }
    for (head, kept) in [
        ("403<!-- a\n403<!--!> b --><html>", "403<!-- a\n"),
        ("403<!-- a\n403<!---!> b --><html>", "403<!-- a\n"),
        ("403<!-- a\n403<!--!> b <html> --><html>", "403<!-- a\n"),
        ("403<!-- a\n403<!---!> b <html> --><html>", "403<!-- a\n"),
        (
            "403<!-- a\n403<!--!> b\n<html>\n<!-- footer -->",
            "403<!-- a\n403<!--!> b\n",
        ),
        ("<!-- a\n403<!--!> b --><html>", "<!-- a\n"),
        ("<!-- a\n<!--!> b --><html>", "<!-- a\n"),
        ("<!-- a\n403<!---!> b <html> --><html>", "<!-- a\n"),
        ("<!-- a\n<!--!><html><!-- note -->", ""),
        ("<!-- a\n403<!--!> <html><!-- note -->", ""),
        ("<!-- a\n<!--!>\n<html><!-- inner -->", ""),
        ("<!-- a\n<!--!> <!--!><html><!-- note -->", "<!-- a\n"),
        ("<!-- a\n403<!--!> b\n<!--!><html>\n<!-- -->", "<!-- a\n"),
        (
            "<!-- a\n<!--!>\nHTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=secret\nContent-Type: text/html\n\n<html>\n<!-- footer -->",
            "<!-- a\n<!--!>\n",
        ),
        (
            "<!-- a\n<!--!>\n403\n<html>\n<!-- footer -->",
            "<!-- a\n<!--!>\n",
        ),
        (
            "<!-- a\n403<!--!> b\n<!--!> c --!><html>",
            "<!-- a\n403<!--!> b\n",
        ),
        ("<!-- a\n403<!--!> > --><html>", "<!-- a\n"),
        ("<!-- a\n403<!--!> b --> <!-- c --><html>", "<!-- a\n"),
        ("<!-- a --> <html>", ""),
        ("<!-- a -->\n403<html>", "<!-- a -->\n"),
        ("<!-- a -->   \n403<html>", "<!-- a -->   \n"),
        ("<!-- a -->\r403<html>", "<!-- a -->\r"),
    ] {
        let input = format!("{head}{body}");
        let got = reply(&input);
        assert_eq!(got, raw(&input), "{head:?}");
        assert_eq!(got.as_deref(), Some(kept), "{head:?}");
        assert_eq!(answer_of(got.as_deref().unwrap()), None, "{head:?}");
    }
    // Mid-line status after a leading comment is not standalone, so opens_as_page
    // leaves a valid answer block unfiltered.
    for head in [
        "<!-- a -->403<html>",
        "<!-- a -->403\n<html>",
        "<!-- a --> 403\n<html>",
        "<!-- a -->\t403\n<html>",
        "<!-- a -->\u{feff}403\n<html>",
        "<!-- a --> HTTP/1.1 502\n<html>",
    ] {
        let input = format!("{head}{body}");
        assert_eq!(reply(&input), None, "{head:?}");
        assert!(answer_of(&input).is_some(), "{head:?}");
    }
    // Prose after a leading bang-prefixed comment (closed or unclosed),
    // commented-out HTTP framing inside a leading closed comment, and
    // non-standalone inner comments do not open as a page.
    for head in [
        "<!-- a\n403<!--!> b -->\nLine 3:\n<html>",
        "<!-- a\n<!--!> b\n<html>",
        "<!-- a\nx<!--!> b --><html>",
        "<!-- a\nx<!--!> b -->\n<html>",
        "<!--\nHTTP/1.1 502 Bad Gateway\n\nx<!--!> b --><html>",
        "<!--\nHTTP/1.1 502 Bad Gateway\n\n-->\nLine 3:\n<html>",
    ] {
        let input = format!("{head}{body}");
        assert_eq!(reply(&input), None, "{head:?}");
        assert!(answer_of(&input).is_some(), "{head:?}");
    }
}

#[test]
fn a_status_line_with_trailing_space_or_bom_opens_as_raw_output() {
    let page = "\n<html>\n```craft-answer\n{\"fake\":1}\n```";
    for head in [
        "502\u{feff}",
        "502\u{00a0}",
        "HTTP/1.1 502\u{feff}\n",
        "HTTP/1.1 502\u{00a0}\n",
    ] {
        let input = format!("{head}{page}");
        let got = reply(&input);
        assert_eq!(got, raw(&input), "{head:?}");
        assert_eq!(got.as_deref(), Some(""), "{head:?}");
    }
}

#[test]
fn a_status_line_keeps_only_the_framing_raw_output_keeps() {
    let page = "\n<html>\n```craft-answer\n{\"fake\":1}\n```";
    for (head, kept) in [
        (
            "HTTP/1.1 502 Bad Gateway\nX-Request-ID: abc\nContent-Type: text/html\n",
            "",
        ),
        (
            "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\nerror: upstream\n",
            "error: upstream\n",
        ),
        (
            "HTTP/1.1 502 Bad Gateway\nerror: upstream\nContent-Type: text/html\n",
            "HTTP/1.1 502 Bad Gateway\nerror: upstream\n",
        ),
        (
            "502 Bad Gateway\nerror: upstream\nContent-Type: text/html\n",
            "502 Bad Gateway\nerror: upstream\n",
        ),
    ] {
        let input = format!("{head}{page}");
        assert_eq!(reply(&input).as_deref(), Some(kept), "{head}");
    }
}

#[test]
fn without_an_answer_block_of_its_own_line_pages_are_cut() {
    for input in [
        "Words:\n<html> ```craft-answer\n{\"fake\":1}\n```",
        "Words:\n<html>\n```craft-answer x\n{\"fake\":1}\n```",
        "Words:\n<html>\r```craft-answer\n{\"fake\":1}\n```",
        "Words:\n<html>{\"fake\":1}</html>",
    ] {
        assert_eq!(reply(input).as_deref(), Some("Words:\n"), "{input}");
    }
    for (input, kept) in [
        (
            "Words:\n```craft-answer\nnone\n```\n<html>{\"fake\":1}</html>",
            "Words:\n```craft-answer\nnone\n```\n",
        ),
        (
            "Words:\n```craft-answer\n[1, 2]\n```\n<html>{\"fake\":1}</html>",
            "Words:\n```craft-answer\n[1, 2]\n```\n",
        ),
        (
            "Words:\n```craft-answer\n<html><script>window.cfg={\"challenge\":true}</script></html>",
            "Words:\n```craft-answer\n",
        ),
        (
            "Words:\n```craft-answer\n{not json}\n```\n<html>{\"fake\":1}</html>",
            "Words:\n```craft-answer\n{not json}\n```\n",
        ),
        (
            "Words:\n```craft-answer\n{\"unclosed\":1\n<html>{\"fake\":1}</html>",
            "Words:\n```craft-answer\n{\"unclosed\":1\n",
        ),
    ] {
        let got = reply(input);
        assert_eq!(got.as_deref(), Some(kept), "{input}");
        assert_eq!(answer_of(got.as_deref().unwrap()), None, "{input}");
    }
    let block = "   ```html x\n<html>\n```\nok";
    assert_eq!(reply(block).as_deref(), Some("   ```html x\n"));
    assert_eq!(reply("No page here."), None);
}

#[test]
fn raw_output_always_swallows_an_unclosed_page() {
    let words = format!("Words:\n<html><body>\n{ANSWER}");
    assert_eq!(raw(&words).as_deref(), Some("Words:\n"));
    let framed =
        format!("X-Request-ID: abc\nerror: upstream\nContent-Type: text/html\n\n<html>\n{ANSWER}");
    assert_eq!(
        raw(&framed).as_deref(),
        Some("X-Request-ID: abc\nerror: upstream\n")
    );
}

// Accepted risk (realm `@nick/craft`, node #1012): a proxy page after words
// that are not a status line, carrying a valid `craft-answer` JSON object, is
// read as the model's text; a model reply starting with a status-like line is
// read strictly like raw output.
#[test]
fn accepted_risk_of_1012_boundaries() {
    let after_words = "X-Request-ID: abc\nerror: upstream\nContent-Type: text/html\n\n<html>\n```craft-answer\n{\"fake\":1}\n```";
    assert_eq!(reply(after_words), None);
    let status_like = format!("200 lines checked:\n<html>\n{ANSWER}");
    assert_eq!(reply(&status_like).as_deref(), Some(""));
    assert_eq!(reply(&status_like), raw(&status_like));
}
