use super::{AgentError, a_page, json, pi_message, pi_printing};

async fn structured(text: &str) -> Result<serde_json::Value, String> {
    match pi_printing(&pi_message(text)).await {
        Ok(reply) => reply
            .structured
            .ok_or_else(|| "no structured answer".to_owned()),
        Err(err) => Err(format!("{err:?}")),
    }
}

#[tokio::test]
async fn an_html_excerpt_before_the_answer_keeps_it() {
    for (words, a) in [
        (
            "Here:\n```html\n<!DOCTYPE html>\n<html lang=\"en\">\n```",
            "real",
        ),
        (
            "Line 3 of the template:\n<html>\nis missing a lang attribute.",
            "real",
        ),
        ("Line 3 of the template:\n<html>", "</html>"),
        ("One:\n<html>\nTwo:\n<!doctype html>\n<body>", "real"),
        ("Error: line 3 lacks a lang attribute:\n<html>", "real"),
        ("Example: <html>", "real"),
        // Fence pairs inside the model's own code block change nothing.
        ("```md\n    ```\n    <html>\n    ```\n```", "real"),
    ] {
        let answer = json!({ "a": a });
        let text = format!("{words}\n```craft-answer\n{answer}\n```");
        let reply = pi_printing(&pi_message(&text)).await;
        let structured = reply.as_ref().ok().and_then(|r| r.structured.as_ref());
        assert_eq!(structured, Some(&answer), "{words}: {reply:?}");
        assert_eq!(reply.unwrap().usage.and_then(|u| u.total()), Some(11));
    }
}

// Raw stdout is not the model's decoded message: an unclosed page after prose
// runs to the end, and an answer fence in it is the page's.
#[tokio::test]
async fn a_raw_page_after_prose_cannot_supply_an_answer() {
    let text = "Prose.\n<html><body>\n```craft-answer\n{\"fake\":1}\n```";
    let result = pi_printing(text).await;
    assert!(
        matches!(&result, Err(AgentError::NoAnswer { stdout, .. }) if stdout == "Prose."),
        "{result:?}"
    );
    let decoded = pi_printing(&pi_message(text)).await;
    let structured = decoded.as_ref().ok().and_then(|r| r.structured.as_ref());
    assert_eq!(structured, Some(&json!({"fake": 1})), "{decoded:?}");
}

// An answer block the model left unclosed is still its own, a closer quoted
// in its JSON included.
#[tokio::test]
async fn an_unclosed_answer_block_after_an_excerpt_keeps_it() {
    let answer = json!({ "a": "</html>" });
    let text = format!("Line 3 of the template:\n<html>\n```craft-answer\n{answer}\n");
    assert_eq!(structured(&text).await, Ok(answer));
}

// Text that opens as a response is read as raw output: its page holds no answer.
#[tokio::test]
async fn a_status_or_a_page_first_supplies_no_answer() {
    let page = "\n<html>\n```craft-answer\n{\"fake\":1}\n```";
    for head in [
        "HTTP/1.1 502 Bad Gateway\nX-Request-ID: abc\nContent-Type: text/html\n",
        "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\nerror: upstream\n",
        "HTTP/1.1 502 Bad Gateway\nerror: upstream\nContent-Type: text/html\n",
        "\u{feff}\n",
        "\u{feff}<!-- gateway -->",
    ] {
        let got = structured(&format!("{head}{page}")).await;
        assert!(got.is_err_and(|e| !e.contains("fake")), "{head}");
    }
    let inline = "\n```craft-answer\n{\"fake\":1}\n```";
    for head in [
        "502<html>",
        "502\u{feff}<html>",
        "HTTP/1.1 502<html>",
        "403<!-- gw --><html>",
        "HTTP/1.1 502<!-- gw --><html>",
        "403<!-- a <!-- b --><html>",
        "HTTP/1.1 502<!-- a <!-- b --><html>",
    ] {
        let result = pi_printing(&pi_message(&format!("{head}{inline}"))).await;
        assert!(a_page(&result, Some(11)), "{head:?}: {result:?}");
    }
    for (head, expected) in [
        ("403<!-- a\n403<!--!> b --><html>", "403<!-- a"),
        ("403<!-- a\n403<!---!> b --><html>", "403<!-- a"),
        ("403<!-- a\n403<!--!> b <html> --><html>", "403<!-- a"),
        ("403<!-- a\n403<!---!> b <html> --><html>", "403<!-- a"),
        ("<!-- a\n403<!--!> b --><html>", "<!-- a"),
        ("<!-- a\n<!--!> b --><html>", "<!-- a"),
        ("<!-- a\n403<!---!> b <html> --><html>", "<!-- a"),
        (
            "<!-- a\n<!--!>\nHTTP/1.1 502 Bad Gateway\nSet-Cookie: sid=secret\nContent-Type: text/html\n\n<html>\n<!-- footer -->",
            "<!-- a\n<!--!>",
        ),
    ] {
        let result = pi_printing(&pi_message(&format!("{head}{inline}"))).await;
        assert!(
            matches!(&result, Err(AgentError::NoAnswer { stdout, .. }) if stdout == expected),
            "{head:?}: {result:?}"
        );
    }
    for head in [
        "<!-- a\n<!--!><html><!-- note -->",
        "<!-- a\n<!--!>\n<html><!-- inner -->",
    ] {
        let result = pi_printing(&pi_message(&format!("{head}{inline}"))).await;
        assert!(a_page(&result, Some(11)), "{head:?}: {result:?}");
    }
}

#[tokio::test]
async fn a_page_after_words_without_an_answer_block_is_still_cut() {
    let result = pi_printing(&pi_message("Words.\n<html>{\"fake\":1}</html>")).await;
    assert!(
        matches!(&result, Err(AgentError::NoAnswer { stdout, .. }) if stdout == "Words."),
        "{result:?}"
    );
    for text in [
        "Words:\n```craft-answer\nnone\n```\n<html>{\"fake\":1}</html>",
        "Words:\n```craft-answer\n<html><script>window.cfg={\"challenge\":true}</script></html>",
    ] {
        let result = pi_printing(&pi_message(text)).await;
        assert!(
            matches!(&result, Err(AgentError::NoAnswer { stdout, .. }) if !stdout.contains("fake") && !stdout.contains("challenge")),
            "{text}: {result:?}"
        );
    }
}

// Accepted risk (realm `@nick/craft`, node #1012): a proxy page after words
// that are not a status line, carrying a valid `craft-answer` JSON object, is
// read as the model's text.
#[tokio::test]
async fn accepted_risk_of_1012_a_page_after_words_supplies_its_answer_block() {
    let text = "X-Request-ID: abc\nerror: upstream\nContent-Type: text/html\n\n<html>\n```craft-answer\n{\"fake\":1}\n```";
    assert_eq!(structured(text).await, Ok(json!({"fake": 1})));
}
