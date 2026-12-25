//! What a failed pi run hands on as the host's words (realm @nick/craft, node #1012): never a
//! proxy's page, on any channel or exit, and always the diagnostic beside it.

use super::{AgentBackend, AgentError, json, pi, pi_message, request, script};
use craft_agent::AgentReply;

const PAGE: &str = "a proxy returned a page";

async fn exiting(stdout: &str, stderr: &str, code: i32) -> Result<AgentReply, AgentError> {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("out"), stdout)?;
    std::fs::write(dir.path().join("err"), stderr)?;
    pi(script(
        dir.path(),
        "pi",
        &format!("cat out; cat err >&2; exit {code}"),
    )?)
    .run(&request(dir.path()))
    .await
}

fn failed(words: &str) -> String {
    json!({"type":"message_end","message":{
        "role":"assistant", "stopReason":"error", "content":[], "errorMessage":words
    }})
    .to_string()
}

/// The failure of each run pi can say `text` in: its failed message at either exit, and on a
/// failed exit its bare output and its stderr.
async fn said_in_each_channel(text: &str) -> Vec<AgentError> {
    let message = failed(text);
    let mut errors = Vec::new();
    for (out, err, code) in [
        (message.as_str(), "", 0),
        (message.as_str(), "", 1),
        (text, "", 1),
        ("", text, 1),
    ] {
        errors.extend(exiting(out, err, code).await.err());
    }
    assert_eq!(errors.len(), 4, "{text}: a run answered: {errors:?}");
    errors
}

#[tokio::test]
async fn a_page_is_cut_from_every_field_of_a_failure() {
    for nl in ["\n", "\r\n"] {
        let page = format!("503 <html>{nl}private-marker{nl}</html>");
        for e in said_in_each_channel(&page).await {
            assert!(!format!("{e:?}").contains("private-marker"), "{e:?}");
            assert!(e.to_string().ends_with(&format!(": {PAGE}")), "{e:?}");
        }
        let beside = format!("connection lost{nl}{page}{nl}upstream failure");
        for e in said_in_each_channel(&beside).await {
            let all = format!("{e:?}");
            assert!(!all.contains("private-marker"), "{e:?}");
            assert!(all.contains("connection lost"), "{e:?}");
            assert!(all.contains("upstream failure"), "{e:?}");
        }
    }
}

/// What a run says of `text` as its failed message, then as its stderr; empty when it said it in
/// any other way.
async fn failed_or_on_stderr(text: &str) -> [String; 2] {
    let mut said = [String::new(), String::new()];
    if let Err(AgentError::Quit { errors, stdout, .. }) = exiting(&failed(text), "", 0).await {
        assert_eq!(errors.concat(), stdout, "{text}");
        said[0] = stdout;
    }
    if let Err(AgentError::Quit { stderr, .. }) = exiting("", text, 1).await {
        said[1] = stderr;
    }
    for words in &said {
        assert!(!words.contains("private notice"), "{text}: {words}");
    }
    said
}

#[tokio::test]
async fn a_comment_that_opens_a_page_is_cut_with_it() {
    const REFUSAL: &str = "402: Insufficient Balance";
    for nl in ["\n", "\r\n"] {
        let comment = format!("<!--{nl}  private notice{nl}-->");
        let page = format!("{comment}{nl}<!DOCTYPE html>{nl}<html>x</html>");
        for alone in [
            page.clone(),
            format!("402 {page}"),
            format!("402: {comment}{page}"),
            format!("HTTP/1.1 402 Payment Required{nl}Content-Type: text/html{nl}{nl}{page}"),
            format!("HTTP/1.1 502 Bad Gateway{nl}Server: nginx{nl}{nl}403 Forbidden {page}"),
            // The status on the line above the comment.
            format!("402{nl}{page}"),
            format!("402{nl}<!-- private notice --><!DOCTYPE html><html>x</html>"),
            // Words on the comment's own line go with the page, as without the comment.
            "403 Forbidden: <!-- private notice --><!DOCTYPE html><html>x</html>".to_owned(),
            format!("{REFUSAL} {page}"),
            format!("Error: upstream failure {page}"),
        ] {
            assert_eq!(failed_or_on_stderr(&alone).await, [PAGE; 2], "{alone}");
        }
        for (text, said) in [
            (format!("402 {page}{nl}{REFUSAL}"), REFUSAL),
            (format!("{REFUSAL}{nl}{page}"), REFUSAL),
            (
                format!("{REFUSAL}{nl}<!-- private notice --><html>x</html>"),
                REFUSAL,
            ),
            // A blank line sets the status apart, as without the comment.
            (format!("402{nl}{nl}{page}"), "402"),
            // A page named in the comment is not the one it opens.
            (
                format!("402 <!-- no <html> --><html>x</html>{nl}{REFUSAL}"),
                REFUSAL,
            ),
            (format!("503 <html>x</html>{nl}{page}"), PAGE),
            // Quoted by a page's script, a comment opens nothing after that page.
            (
                format!("<html><script>'<!--'</script></html>{nl}{REFUSAL}{nl}{page}"),
                REFUSAL,
            ),
        ] {
            for got in failed_or_on_stderr(&text).await {
                assert!(got.contains(said), "{text}: {got}");
                assert!(got.contains(PAGE), "{text}: {got}");
            }
        }
    }
    let page = "<!-- private notice -->\n<html>x</html>";
    for (text, said) in [
        // Only the line right above the page is its status.
        (
            format!("connecting\n402\n{page}"),
            format!("connecting\n{PAGE}"),
        ),
        (
            format!("{page}\n{REFUSAL}\n{page}\nlost"),
            format!("{PAGE}\n{REFUSAL}\n\n{PAGE}\nlost"),
        ),
    ] {
        assert_eq!(failed_or_on_stderr(&text).await, [said.as_str(); 2]);
    }
    for kept in [
        "402 <!-- a note -->",
        "402 <!-- a note -->\nlost",
        "402 <!-- cut",
    ] {
        assert_eq!(failed_or_on_stderr(kept).await, [kept; 2]);
    }
}

#[tokio::test]
async fn an_error_document_and_a_name_that_only_opens_like_a_page_are_kept() {
    for text in [
        "402: <error><message>no credits</message></error>",
        "<html-parser> failed",
    ] {
        for e in said_in_each_channel(text).await {
            assert!(e.to_string().ends_with(&format!(": {text}")), "{e:?}");
        }
    }
}

#[tokio::test]
async fn a_clean_exit_with_no_answer_carries_no_page_either() {
    let page = "<html>\nprivate-marker\n</html>";
    // A retried message's page stays in the stream, which is not what pi said last.
    let retried = format!("{}\n{}", failed(page), pi_message("all done"));
    for (out, err) in [
        ("OK", page),
        (retried.as_str(), ""),
        (retried.as_str(), page),
    ] {
        let e = exiting(out, err, 0).await.unwrap_err();
        assert!(matches!(e, AgentError::NoAnswer { .. }), "{e:?}");
        assert!(!format!("{e:?}").contains("private-marker"), "{e:?}");
    }
}

#[tokio::test]
async fn a_json_line_in_a_failed_bare_page_makes_no_stream_of_the_output() {
    for line in [
        r#"{"challenge":true}"#.to_owned(),
        r#"{"type":"agent_start"}"#.to_owned(),
        failed("429 Too Many Requests"),
    ] {
        let page = format!("<html><script>\n{line}\n</script></html>");
        let e = exiting(&format!("{page}\n402: Insufficient Balance"), "", 1)
            .await
            .unwrap_err();
        assert!(
            matches!(&e, AgentError::Quit { errors, .. } if errors == &["402: Insufficient Balance"]),
            "{line}: {e:?}"
        );
        let e = exiting(&page, "", 1).await.unwrap_err();
        assert!(e.to_string().ends_with(&format!(": {PAGE}")), "{e:?}");
    }
    // pi's own events stay a stream: what a tool printed is no word of the host.
    let stream = format!(
        "{}\n{}",
        r#"{"type":"tool_execution_end","result":"402: Insufficient Balance"}"#,
        pi_message("half")
    );
    let e = exiting(&stream, "", 1).await.unwrap_err();
    assert!(
        matches!(&e, AgentError::Quit { errors, stdout, .. } if errors.is_empty() && stdout == "half"),
        "{e:?}"
    );
}

#[tokio::test]
async fn an_error_that_says_nothing_hides_no_stderr() {
    for silent in ["", "  ", "<html>x</html>"] {
        for code in [0, 1] {
            let e = exiting(&failed(silent), "connection lost", code)
                .await
                .unwrap_err();
            assert!(
                matches!(&e, AgentError::Quit { stderr, errors, .. }
                    if stderr == "connection lost" && errors.is_empty()),
                "{silent:?}: {e:?}"
            );
        }
    }
    let e = exiting(&failed(""), "", 1).await.unwrap_err();
    assert!(
        matches!(&e, AgentError::Quit { errors, .. } if errors == &["pi stopped: error"]),
        "{e:?}"
    );
    // One that says something is kept beside stderr, a page in it or not.
    let paged = format!("{PAGE}\n402: Insufficient Balance");
    for (words, said) in [
        ("boom", "boom"),
        ("<html>x</html>\n402: Insufficient Balance", paged.as_str()),
    ] {
        let e = exiting(&failed(words), "connection lost", 1)
            .await
            .unwrap_err();
        assert!(
            matches!(&e, AgentError::Quit { stderr, errors, .. }
                if stderr == "connection lost" && errors == &[said]),
            "{e:?}"
        );
    }
}
