use super::{AgentError, json, pi_message, pi_printing};
use craft_agent::AgentReply;

const ANSWER: &str = "```craft-answer\n{\"a\":\"<html>source</html>\"}\n```";
const PAGE: &str = "<html>example</html>";
const ERROR: &str = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"error","errorMessage":"402: Insufficient Balance","usage":{"input":5,"output":6,"cost":{"total":0.50}}}}"#;
const CHALLENGE: &str = r#"<html><script>window.cfg={"challenge":true}</script></html>"#;

type Outcome = Result<AgentReply, AgentError>;

fn a_page(result: &Outcome, tokens: Option<u64>) -> bool {
    matches!(result, Err(AgentError::Quit { code: Some(0), stdout, errors, spent, .. })
        if stdout == "a proxy returned a page" && errors.is_empty()
            && spent.usage.and_then(|u| u.total()) == tokens && spent.cost_usd == tokens.map(|_| 0.5))
}

fn a_balance_stop(result: &Outcome) -> bool {
    matches!(result, Err(AgentError::Quit { code: Some(0), errors, spent, .. })
        if errors == &["402: Insufficient Balance"]
            && spent.usage.and_then(|u| u.total()) == Some(11) && spent.cost_usd == Some(0.5))
}

fn kept(result: &Outcome, text: &str) -> bool {
    matches!(result, Err(AgentError::NoAnswer { stdout, .. }) if stdout.contains(text))
}

#[tokio::test]
async fn a_carriage_return_before_a_page_keeps_the_next_line_apart() {
    let result = pi_printing(&format!("OK\r{PAGE}\n{ERROR}")).await;
    assert!(a_balance_stop(&result), "{result:?}");
    let text = format!("OK\r{PAGE}\n{ANSWER}\nExample: {{\"decoy\":true}}");
    for out in [text.clone(), pi_message(&text)] {
        let reply = pi_printing(&out).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a":"<html>source</html>"})));
    }
}

#[tokio::test]
async fn a_tag_in_a_leading_comment_does_not_hide_the_page() {
    for comment in [
        "<!-- template: <html> -->",
        "<!-- template:\n<html> -->\n",
        "<!-- a <html> --> <!-- b <!DOCTYPE html> -->",
        "403: <!-- template: <html> -->",
    ] {
        let page = format!("{comment}{CHALLENGE}");
        let twice = format!("{page}\n{page}");
        for (out, tokens) in [(twice.clone(), None), (pi_message(&twice), Some(11))] {
            let result = pi_printing(&out).await;
            assert!(a_page(&result, tokens), "{out}: {result:?}");
        }
        for event in [ERROR.to_owned(), pi_message("{\"fake\":true}")] {
            let out = format!("{comment}<html><script>\n{event}\n</script></html>");
            let result = pi_printing(&out).await;
            assert!(a_page(&result, None), "{out}: {result:?}");
        }
        let result = pi_printing(&format!("{page}\n{ERROR}")).await;
        assert!(a_balance_stop(&result), "{result:?}");
        let quoted = json!({ "document": page });
        for out in [quoted.to_string(), pi_message(&quoted.to_string())] {
            assert_eq!(
                pi_printing(&out).await.unwrap().structured,
                Some(quoted.clone())
            );
        }
        let inline = format!("Example: {}<html>x</html>", comment.replace('\n', " "));
        assert!(
            kept(&pi_printing(&inline).await, "<html>x</html>"),
            "{inline}"
        );
    }
    let tip = format!("Tip: <!-- opens a comment\n{CHALLENGE}\nand --> closes it");
    assert!(kept(&pi_printing(&tip).await, "and --> closes it"), "{tip}");
}

#[tokio::test]
async fn text_on_the_first_line_of_a_confirmed_body_belongs_to_the_page() {
    let head = "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n";
    let markup = [
        CHALLENGE,
        r#"<html><!-- a --><script>{"challenge":true}</script></html>"#,
    ];
    for (sep, gap, markup) in [("\n", "", markup[0]), ("\r\n", "\n", markup[1])] {
        let page = format!("{head}{gap}Bad Gateway: {markup}").replace('\n', sep);
        for (out, tokens) in [(page.clone(), None), (pi_message(&page), Some(11))] {
            let result = pi_printing(&out).await;
            assert!(a_page(&result, tokens), "{out}: {result:?}");
        }
        let result = pi_printing(&format!("{page}{sep}{ERROR}")).await;
        assert!(a_balance_stop(&result), "{result:?}");
    }
    let quoted = json!({ "document": "<html>x</html>" });
    let reply = pi_printing(&format!("{head}{quoted}")).await.unwrap();
    assert_eq!(reply.structured, Some(quoted));
    for head in [
        "",
        "403\n\n",
        "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n",
    ] {
        let out = format!("{head}Bad Gateway: <html>x</html>");
        assert!(
            kept(&pi_printing(&out).await, "Bad Gateway: <html>x</html>"),
            "{out}"
        );
    }
}

#[tokio::test]
async fn raw_fence_after_page() {
    let reply = pi_printing(&format!("{PAGE}\n{ANSWER}")).await.unwrap();
    assert_eq!(reply.structured, Some(json!({"a":"<html>source</html>"})));
    assert_eq!(
        (reply.usage, reply.cost_usd, reply.identity),
        (None, None, None)
    );
}

#[tokio::test]
async fn assistant_fence_after_page() {
    let reply = pi_printing(&pi_message(&format!("{PAGE}\n{ANSWER}")))
        .await
        .unwrap();
    assert_eq!(reply.structured, Some(json!({"a":"<html>source</html>"})));
    assert_eq!(reply.identity.unwrap().models, ["p/m"]);
    assert_eq!(reply.usage.unwrap().total(), Some(11));
    assert_eq!(reply.cost_usd, Some(0.5));
}

#[tokio::test]
async fn host_failure_after_page_keeps_its_words_and_spend() {
    let result = pi_printing(&format!("{PAGE}\n{ERROR}")).await;
    let Err(AgentError::Quit {
        code,
        errors,
        spent,
        stdout,
        ..
    }) = result
    else {
        panic!("{result:?}");
    };
    assert_eq!(code, Some(0));
    assert_eq!(errors, ["402: Insufficient Balance"]);
    assert_eq!(stdout, errors[0]);
    assert_eq!(spent.usage.unwrap().total(), Some(11));
    assert_eq!(spent.cost_usd, Some(0.5));
}

#[tokio::test]
async fn only_events_outside_the_document_contribute() {
    let event = pi_message(ANSWER);
    for (open, close) in [("<script>", "</script>"), ("<!--", "-->")] {
        let page = format!("<html>{open}</html>\n{ERROR}\n{ANSWER}\n{close}</html>");
        for out in [format!("{page}\n{event}"), format!("{event}\n{page}")] {
            let reply = pi_printing(&out).await.unwrap();
            assert_eq!(reply.structured, Some(json!({"a":"<html>source</html>"})));
            assert_eq!(reply.identity.unwrap().models, ["p/m"]);
            assert_eq!(reply.usage.unwrap().total(), Some(11));
            assert_eq!(reply.cost_usd, Some(0.5));
        }
    }
}

#[tokio::test]
async fn an_event_quoted_in_assistant_text_is_not_a_host_failure() {
    let text = format!("{PAGE}\n{ERROR}\n{ANSWER}");
    let reply = pi_printing(&pi_message(&text)).await.unwrap();
    assert_eq!(reply.structured, Some(json!({"a":"<html>source</html>"})));
    assert_eq!(reply.usage.unwrap().total(), Some(11));
}

#[tokio::test]
async fn a_page_among_independent_words_cannot_supply_an_answer() {
    for text in [
        "OK\n \u{feff}<html>{\"status\":403}</html>".to_owned(),
        format!("<html>\n{ANSWER}\n</html>\nOK"),
    ] {
        for (out, tokens) in [(text.clone(), None), (pi_message(&text), Some(11))] {
            let result = pi_printing(&out).await;
            assert!(
                matches!(&result, Err(AgentError::NoAnswer { stdout, spent, .. }) if stdout == "OK"
                    && spent.usage.and_then(|u| u.total()) == tokens && spent.cost_usd == tokens.map(|_| 0.5)),
                "{result:?}"
            );
        }
    }
}

#[tokio::test]
async fn a_framed_page_is_not_an_answer_or_a_marker_in_a_string() {
    for prefix in [
        "403: ",
        "HTTP/2 502\nContent-Type: text/html\n\n",
        "<!-- gateway -->\n",
    ] {
        let page = format!("{prefix}<html>{{\"status\":403}}</html>");
        let answer = json!({"a":page});
        for (out, tokens) in [(page.clone(), None), (pi_message(&page), Some(11))] {
            let result = pi_printing(&out).await;
            assert!(
                matches!(&result, Err(AgentError::Quit { code: Some(0), stdout, errors, spent, .. })
                    if stdout == "a proxy returned a page" && errors.is_empty()
                        && spent.usage.and_then(|u| u.total()) == tokens && spent.cost_usd == tokens.map(|_| 0.5)),
                "{result:?}"
            );
        }
        let after = format!("{page}\n```craft-answer\n{answer}\n```");
        for out in [
            answer.to_string(),
            pi_message(&answer.to_string()),
            pi_message(&after),
            after,
        ] {
            assert_eq!(
                pi_printing(&out).await.unwrap().structured.as_ref(),
                Some(&answer)
            );
        }
    }
}
