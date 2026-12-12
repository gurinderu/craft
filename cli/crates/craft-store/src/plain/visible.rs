//! What the reviewed repository wrote — a changed file's path, a ref, a consumer's path or line,
//! a manifest's URL or version — as a terminal or a report shows it: every control character and
//! every character [`super::invisible`] names spelled as JSON's `\uXXXX` of its UTF-16 units, so
//! no escape, line break or carriage return reaches the terminal and a reader sees each one rather
//! than nothing. A backslash stands as written, as JSON's own escapes need it to (a serialized line
//! is spelled whole): a name that spells `\u001b` itself reads like one holding ESC, and the
//! stored data, which keeps the raw bytes, tells them apart (realm @nick/craft, node #884).

/// Pushes `c` onto `out` as JSON's `\uXXXX` of its UTF-16 units.
pub(super) fn spell(c: char, out: &mut String) {
    for unit in c.encode_utf16(&mut [0; 2]) {
        out.push_str(&format!("\\u{unit:04x}"));
    }
}

/// Whether `c` is spelled rather than shown: a control character, or one
/// [`super::invisible`] names.
pub(super) fn hidden(c: char) -> bool {
    c.is_control() || super::invisible(c)
}

/// `text` with every control character — a line break, a tab and a carriage return among them —
/// and every invisible format character spelled as `\uXXXX`, the rest as written: one line that
/// hides nothing and drops nothing.
#[must_use]
pub fn visible(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if hidden(c) {
            spell(c, &mut out);
        } else {
            out.push(c);
        }
    }
    out
}

/// `text` line by line as [`visible`] shows each, its own line breaks kept: a text of several
/// lines a pane shows as written.
#[must_use]
pub fn visible_lines(text: &str) -> String {
    text.split('\n').map(visible).collect::<Vec<_>>().join("\n")
}
