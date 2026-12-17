use super::{CHALLENGE, ERROR, a_balance_stop, a_page, json, kept, pi_message, pi_printing};

const HEAD: &str = "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n";

#[tokio::test]
async fn a_quote_or_brace_on_the_first_body_line_stays_with_the_page() {
    for line in [
        format!("Upstream \"api\" failed: {CHALLENGE}"),
        format!("{{blocked}} {CHALLENGE}"),
        json!({ "document": CHALLENGE }).to_string(),
    ] {
        let page = format!("{HEAD}{line}");
        for (out, tokens) in [(page.clone(), None), (pi_message(&page), Some(11))] {
            let result = pi_printing(&out).await;
            assert!(a_page(&result, tokens), "{out}: {result:?}");
        }
        let result = pi_printing(&format!("{page}\n{ERROR}")).await;
        assert!(a_balance_stop(&result), "{result:?}");
    }
}

#[tokio::test]
async fn the_same_words_without_a_confirmed_body_are_kept() {
    let words = "Upstream \"api\" failed: <html>x</html>";
    for head in [
        "",
        "403\n\n",
        "HTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n",
    ] {
        let text = format!("{head}{words}");
        // The event carries the words escaped, as a JSON string.
        let escaped = json!(words).to_string();
        let escaped = escaped.trim_matches('"');
        for (out, words) in [(text.clone(), words), (pi_message(&text), escaped)] {
            assert!(kept(&pi_printing(&out).await, words), "{out}");
        }
    }
    let quoted = json!({ "document": "<html>x</html>" });
    for out in [quoted.to_string(), pi_message(&quoted.to_string())] {
        let reply = pi_printing(&out).await.unwrap();
        assert_eq!(reply.structured, Some(quoted.clone()));
    }
}

#[tokio::test]
async fn a_json_body_without_markup_is_kept() {
    let answer = json!({ "a": "\"quoted\" {braced}" });
    let text = format!("{HEAD}{answer}");
    for out in [text.clone(), pi_message(&text)] {
        let reply = pi_printing(&out).await.unwrap();
        assert_eq!(reply.structured, Some(answer.clone()), "{out}");
    }
}
