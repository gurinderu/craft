//! Where raw text ends: at its end tag, which in a script its escaped states
//! may hide (the HTML script data states).

use super::tag_end;

// The name must be followed by a delimiter: `</script<` is text, and so
// `<scripts>` nests nothing.
fn named(tail: &str, tag: &str) -> bool {
    tail.strip_prefix(tag)
        .is_some_and(|rest| rest.starts_with([' ', '\t', '\r', '\n', '\x0c', '/', '>']))
}

pub(super) fn raw_end<'a>(mut text: &'a str, tag: &str) -> Option<&'a str> {
    match tag {
        "script" => return script_end(text),
        // No end tag ends it.
        "plaintext" => return Some(""),
        _ => {}
    }
    loop {
        let (_, tail) = text.split_once("</")?;
        if named(tail, tag) {
            return tag_end(tail);
        }
        text = tail;
    }
}

#[derive(Clone, Copy)]
enum Script {
    Data,
    // Inside `<!--`.
    Escaped,
    // Inside `<script` within the escape: its `</script>` only unnests.
    Double,
}

// Lowercased text after `<script>`, one character at a time from each `<`
// or `-`. Without a real end tag the script runs to the end.
fn script_end(mut text: &str) -> Option<&str> {
    let mut state = Script::Data;
    loop {
        let at = text.find(['<', '-'])?;
        text = text.split_at(at).1;
        let close = text.strip_prefix("</").filter(|tail| named(tail, "script"));
        let nests = text
            .strip_prefix('<')
            .is_some_and(|tail| named(tail, "script"));
        state = match state {
            // Its own dashes may close it at once: `<!-->`.
            Script::Data if text.starts_with("<!--") => Script::Escaped,
            Script::Escaped | Script::Double if text.starts_with("-->") => Script::Data,
            Script::Data | Script::Escaped if close.is_some() => return close.and_then(tag_end),
            Script::Escaped if nests => Script::Double,
            Script::Double if close.is_some() => Script::Escaped,
            Script::Data | Script::Escaped | Script::Double => state,
        };
        text = text.split_at(1).1;
    }
}
