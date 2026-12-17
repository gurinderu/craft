use crate::proxy::{reply as raw, reply_text as reply};

const ANSWER: &str = "```craft-answer\n{\"a\":\"real\"}\n```";

#[test]
fn an_html_excerpt_in_the_models_words_keeps_the_answer_after_it() {
    for words in [
        "Here:\n```html\n<!DOCTYPE html>\n<html lang=\"en\">\n```",
        "The page starts:\n```html\n<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n```",
        "Line 3 of the template:\n<html>\nis missing a lang attribute.",
        "Line 3 of the template:\n<html>",
    ] {
        let input = format!("{words}\n{ANSWER}");
        let kept = reply(&input).unwrap_or_else(|| input.clone());
        assert!(kept.contains(ANSWER), "{words}: {kept:?}");
    }
}

#[test]
fn a_closer_inside_the_answer_does_not_end_the_excerpt() {
    let answer = "```craft-answer\n{\"a\":\"</html>\"}\n```";
    let input = format!("Line 3 of the template:\n<html>\n{answer}\nnext");
    assert!(
        reply(&input).is_some_and(|kept| kept.contains(answer)),
        "{input}"
    );
}

#[test]
fn an_unclosed_answer_block_keeps_a_closer_inside_it() {
    for (page, closer) in [("<html>", "</html>"), ("<!doctype html>", "</body>")] {
        let answer = format!("```craft-answer\n{{\"a\":\"{closer}\"}}\n");
        let input = format!("Line 3 of the template:\n{page}\n{answer}");
        let kept = format!("Line 3 of the template:\n{answer}");
        assert_eq!(reply(&input), Some(kept), "{page}");
    }
}

#[test]
fn framing_kept_before_a_page_is_not_the_models_words() {
    let page = "\n<html>\n```craft-answer\n{\"fake\":1}\n```";
    for (head, kept) in [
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
        assert_eq!(
            reply(&format!("{head}{page}")).as_deref(),
            Some(kept),
            "{head}"
        );
    }
}

#[test]
fn a_page_without_words_before_it_still_holds_a_fence() {
    for input in [
        format!("<!DocType html>\n{ANSWER}"),
        format!("<html>\n{ANSWER}"),
        format!("<!-- gateway -->\n<html>\n{ANSWER}"),
        format!("403: <html>\n{ANSWER}"),
        format!("<html>x</html>\n<html>\n{ANSWER}"),
    ] {
        assert_eq!(reply(&input).as_deref(), Some(""), "{input}");
    }
    let event = "{\"type\":\"turn_start\"}\n";
    let after_events = reply(&format!("{event}<html>\n{ANSWER}"));
    assert_eq!(after_events.as_deref(), Some(event));
    let closed = format!("OK\n<html>\n{ANSWER}\n</html>\n429");
    assert_eq!(reply(&closed).as_deref(), Some("OK\n429"));
}

#[test]
fn a_closed_fence_ends_the_models_code_block() {
    let input = format!("```html\n<p>x</p>\n```\n<html>\n402\n</html>\n{ANSWER}");
    assert_eq!(
        reply(&input).as_deref(),
        Some(&*format!("```html\n<p>x</p>\n```\n{ANSWER}"))
    );
}

#[test]
fn a_closed_comment_before_the_answer_is_not_stripped_with_it() {
    let input = "<!-- x -->\n```craft-answer\n{\"a\":1}\n```\nnext -->\n<html>x</html>";
    let kept = reply(input).unwrap_or_else(|| input.to_owned());
    assert!(kept.contains("```craft-answer\n{\"a\":1}\n```"), "{kept:?}");
}

#[test]
fn a_confirmed_body_in_a_code_block_is_still_a_page() {
    let head = "```http\nHTTP/1.1 502 Bad Gateway\nContent-Type: text/html\n\n";
    let input = format!("{head}<html>\n402");
    assert_eq!(reply(&input).as_deref(), Some("```http\n"));
}

#[test]
fn only_an_answer_fence_of_its_own_line_ends_an_excerpt() {
    for input in [
        "Words:\n<html> ```craft-answer\n402",
        "Words:\n<html>\n```craft-answer x\n402",
        // The line rule the answer reader keeps: `\r` alone ends no line.
        "Words:\n<html>\r```craft-answer\n402",
        "Words:\n<html>\n```craft-answer\r402\n",
    ] {
        assert_eq!(reply(input).as_deref(), Some("Words:\n"), "{input}");
    }
    let closed = format!("Words:\n<html>x</html>\nmore\n{ANSWER}");
    assert_eq!(reply(&closed), Some(format!("Words:\nmore\n{ANSWER}")));
}

#[test]
fn a_code_block_opens_only_at_a_line_start() {
    for block in ["```html\n\n<html>\n```", "````\n```\n<html>\n````"] {
        assert_eq!(
            reply(&format!("{block}\nThe tag is unclosed.")),
            None,
            "{block}"
        );
    }
    let comment = "<!-- a -->```\n<html>x</html>\n429";
    assert_eq!(reply(comment).as_deref(), Some("<!-- a -->```\n429"));
}

#[test]
fn a_code_block_opens_only_as_markdown_opens_one() {
    for stray in ["```x``` is the call", "    ```"] {
        let input = format!("{stray}\nHello\n<html>{{\"fake\":1}}</html>");
        assert_eq!(reply(&input), Some(format!("{stray}\nHello\n")), "{stray}");
    }
    let opener = "   ```html x\n<html>\n```\nok";
    assert_eq!(reply(opener), None);
}

#[test]
fn raw_output_keeps_no_excerpt_rule() {
    let block = "Here:\n```html\n<!DOCTYPE html>\n```";
    assert_eq!(
        raw(&format!("{block}\n{ANSWER}")).as_deref(),
        Some("Here:\n```html\n")
    );
    let words = format!("Words:\n<html><body>\n{ANSWER}");
    assert_eq!(raw(&words).as_deref(), Some("Words:\n"));
}
