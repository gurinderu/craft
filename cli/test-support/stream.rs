//! A line of a text that parses as an event, found where none may be: the event stream's lines are
//! stderr's, so a run's stdout is the answer's alone (realm @nick/craft, node #690). One file for
//! the review's, the triage's and the audit's tests, each including it by `#[path]`.

use serde_json::Value;

/// The first line of `text` that parses as an event: an object with a `type`.
pub fn event_on(text: &str) -> Option<&str> {
    text.lines().find(|line| {
        serde_json::from_str::<Value>(line)
            .is_ok_and(|event| event.get("type").is_some_and(|kind| !kind.is_null()))
    })
}

/// Fails on the first line of `text` that parses as an event.
pub fn no_event(what: &str, text: &str) {
    let event = event_on(text);
    assert!(event.is_none(), "an event on {what}: {event:?}");
}

#[cfg(test)]
mod tests {
    use super::{event_on, no_event};

    #[test]
    fn a_line_that_is_an_event_is_found_and_no_other_line_is() {
        let found = event_on("the answer\n{\"type\":\"log\",\"line\":\"l\"}\n");
        assert_eq!(
            found.map(str::trim_end),
            Some("{\"type\":\"log\",\"line\":\"l\"}")
        );
        for text in [
            "",
            "the answer",
            "{\"verdict\":\"Approve\"}",
            "{\"type\":null}",
            "[1]",
        ] {
            assert_eq!(event_on(text), None, "{text}");
        }
    }

    #[test]
    #[should_panic(expected = "an event on stdout: ")]
    fn an_event_fails_the_text_it_is_found_in() {
        no_event("stdout", "the answer\n{\"type\":\"log\",\"line\":\"l\"}\n");
    }
}
