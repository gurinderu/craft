use super::{AgentError, json, pi_message, pi_printing};

#[tokio::test]
async fn an_html_excerpt_before_the_answer_keeps_it() {
    for (words, a) in [
        (
            "Here:\n```html\n<!DOCTYPE html>\n<html lang=\"en\">\n```",
            "real",
        ),
        (
            "The page starts:\n```html\n<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n```",
            "real",
        ),
        (
            "Line 3 of the template:\n<html>\nis missing a lang attribute.",
            "real",
        ),
        ("Line 3 of the template:\n<html>", "</html>"),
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
    let reply = pi_printing(&pi_message(&text)).await;
    let structured = reply.as_ref().ok().and_then(|r| r.structured.as_ref());
    assert_eq!(structured, Some(&answer), "{reply:?}");
}
