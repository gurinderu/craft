//! pi's own lifecycle events, alone or beside a proxy page, are never taken for the answer
//! (realm @nick/craft, nodes #1012, #1034).

use super::{AgentError, json, pi_message, pi_printing};

/// The first three lines of a real `pi -p --mode json` of pi 1.7.0.
const OPENING: &str = r#"{"type":"session","version":3,"id":"01a24b79-fc7f-756d-8f6f-ed8f69b7761d","timestamp":"2026-12-06T13:10:15.423Z","cwd":"/tmp/craft-cap/tree"}
{"type":"agent_start"}
{"type":"turn_start"}"#;
const PAGES: [&str; 3] = [
    r#"<html><script>window.config={"challenge":true}</script></html>"#,
    "<!DocType html>\n```craft-answer\n{\"a\":\"private\"}\n```",
    "\u{feff}\n<html>private</html>",
];

fn a_page(result: &Result<craft_agent::AgentReply, AgentError>) -> bool {
    matches!(result, Err(AgentError::Quit { code: Some(0), stdout, errors, .. })
        if stdout == "a proxy returned a page" && errors.is_empty())
}

#[tokio::test]
async fn a_page_beside_pis_lifecycle_events_is_a_page_not_an_event() {
    for page in PAGES {
        for out in [
            format!("{OPENING}\n{page}"),
            format!("{page}\n{OPENING}"),
            format!("{OPENING}\n{page}\n{{\"type\":\"agent_end\",\"messages\":[]}}"),
        ] {
            let result = pi_printing(&out).await;
            assert!(a_page(&result), "{out}: {result:?}");
        }
    }
}

#[tokio::test]
async fn words_left_beside_a_page_and_pis_events_are_no_answer() {
    let result = pi_printing(&format!("{OPENING}\n{}\nstray words", PAGES[0])).await;
    assert!(
        matches!(&result, Err(AgentError::NoAnswer { stdout, .. }) if stdout == "stray words"),
        "{result:?}"
    );
}

#[tokio::test]
async fn pis_events_alone_are_no_reply() {
    for out in [OPENING, r#"{"type":"agent_start"}"#] {
        let result = pi_printing(out).await;
        assert!(
            matches!(&result, Err(AgentError::Quit { code: Some(0), stdout, errors, .. })
                if stdout == "pi ended with no reply" && errors.is_empty()),
            "{out}: {result:?}"
        );
    }
}

#[tokio::test]
async fn an_event_beside_a_bare_object_is_not_the_answer() {
    // A nested object with a `type` of its own is the answer's, never pi's event.
    let answer = "{\"a\":[\n{\"type\":\"bug\"}\n]}";
    let end = r#"{"type":"agent_end","messages":[]}"#;
    let reply = pi_printing(&format!("{OPENING}\n{answer}\n{end}"))
        .await
        .unwrap();
    assert_eq!(reply.structured, Some(json!({"a": [{"type": "bug"}]})));
}

#[tokio::test]
async fn an_assistant_reply_with_no_text_is_still_a_reply() {
    let result = pi_printing(&format!("{OPENING}\n{}", pi_message(""))).await;
    assert!(
        matches!(&result, Err(AgentError::NoAnswer { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn an_assistant_answer_beside_a_page_and_pis_events_keeps_its_object() {
    let message = pi_message("```craft-answer\n{\"a\":\"y\"}\n```");
    let end = r#"{"type":"turn_end"}"#;
    for out in [
        format!("{OPENING}\n{}\n{message}\n{end}", PAGES[0]),
        format!("{OPENING}\n{message}\n{}\n{end}", PAGES[2]),
    ] {
        let reply = pi_printing(&out).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a": "y"})), "{out}");
        assert_eq!(reply.identity.unwrap().models, ["p/m"]);
        assert_eq!(reply.usage.and_then(|u| u.total()), Some(11));
        assert_eq!(reply.cost_usd, Some(0.5));
    }
}

#[tokio::test]
async fn a_bare_object_is_kept_beside_a_page() {
    for out in [
        r#"{"a":"y"}"#.to_owned(),
        format!("{}\n{{\"a\":\"y\"}}", PAGES[0]),
    ] {
        let reply = pi_printing(&out).await.unwrap();
        assert_eq!(reply.structured, Some(json!({"a": "y"})), "{out}");
    }
}
