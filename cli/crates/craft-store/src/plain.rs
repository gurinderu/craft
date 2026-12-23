//! craft's one cleaner of what it renders. What an agent wrote, as a terminal may show it: its
//! escape sequences and other control characters dropped, a whitespace control read as a space, a
//! carriage return starting the line over — what it wrote reaches a run's answer, log and report
//! (realm @nick/craft, node #858). What the reviewed repository wrote — a path, a ref — with every
//! control spelled instead ([`visible`], node #884). Kept in the run store's crate, the one every
//! renderer depends on: the progress view, the run store's readers and the binary.

use std::iter::Peekable;
use std::str::Chars;

use crate::js::JsStr;

mod visible;

pub use visible::{visible, visible_lines};

/// The lines of `text`, each plain and trimmed: a carriage return ends a line as a newline does,
/// so a line rewritten in place is read as it was left.
pub fn lines(text: &str) -> impl DoubleEndedIterator<Item = String> + '_ {
    text.split(['\n', '\r']).map(|l| plain(l).trim().to_owned())
}

/// The lines of `text` as a terminal leaves them, each plain and trimmed: of a line redrawn in
/// place by carriage returns, only its last frame that says anything.
pub fn shown(text: &str) -> impl DoubleEndedIterator<Item = String> + '_ {
    text.split('\n').map(|line| {
        line.split('\r')
            .map(|frame| plain(frame).trim().to_owned())
            .rfind(|frame| !frame.is_empty())
            .unwrap_or_default()
    })
}

/// `text` plain line by line: each line [`plain`], its line breaks kept — for a text of several
/// lines, a summary or a log line, that a terminal shows as written.
#[must_use]
pub fn block(text: &str) -> String {
    text.split('\n').map(plain).collect::<Vec<_>>().join("\n")
}

/// `text` [`block`] plain, every line after its first indented by four spaces: what a host or a
/// note said over several lines, under an answer's own line, passes for none of the answer's — a
/// `## Verdict`, a finding's `- ` row —, read as text or as Markdown, where four spaces after a
/// paragraph's line continue it. The JavaScript drivers indent theirs the same way
/// (`integrations/shared/visible-text.mjs`, `indented`; realm @nick/craft, node #884).
#[must_use]
pub fn indented(text: &str) -> String {
    block(text).replace('\n', "\n    ")
}

/// `text` as one plain line: [`plain`], its whitespace folded to single spaces and trimmed.
#[must_use]
pub fn line(text: &str) -> String {
    plain(text)
        .js_split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` as one line that hides nothing: a line break or a tab read as a space, each run of
/// whitespace folded to one and trimmed; every other control character — a carriage return, a
/// NEL (U+0085), a vertical tab or a form feed among them, which a terminal could start a line
/// with or draw over one by — and every character [`invisible`] names shown as JSON's `\uXXXX`
/// of its UTF-16 units. A backslash stands as written: what a refusal quotes is JSON-quoted
/// already, and is shown once. A line break in what it quotes forges no line of its own, and an
/// escape sequence or a control string cut short neither reaches a terminal nor swallows what
/// follows it, as [`plain`] would drop it.
#[must_use]
pub fn escaped_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\n' || c == '\t' {
            out.push(' ');
        } else if visible::hidden(c) {
            visible::spell(c, &mut out);
        } else {
            out.push(c);
        }
    }
    out.js_split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` line by line as [`escaped_line`] shows each, its own line breaks kept — a list an error
/// spells over several lines — and every line after the first indented by two spaces: no line
/// that follows can pass for one of its own, a `craft: ` report or a `{` an events reader takes
/// for an event.
#[must_use]
pub fn escaped_lines(text: &str) -> String {
    text.split('\n')
        .map(escaped_line)
        .collect::<Vec<_>>()
        .join("\n  ")
}

/// `text` with its escape sequences and control characters dropped, and the characters
/// [`invisible`] names — a whitespace control (a tab, a newline) read as a space.
#[must_use]
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        // An escape a control string was cut short by is read as an escape in turn, in this loop:
        // no recursion, however many follow.
        let mut escaping = match c {
            '\u{1b}' => escape(&mut chars),
            '\u{9b}' => {
                csi(&mut chars);
                false
            }
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => string(&mut chars),
            c if c.is_control() && c.is_whitespace() => {
                out.push(' ');
                false
            }
            c if c.is_control() || invisible(c) => false,
            c => {
                out.push(c);
                false
            }
        };
        while escaping {
            escaping = escape(&mut chars);
        }
    }
    out
}

/// Whether `c` is a format character [`plain`] drops, as reordering or hiding what a terminal
/// shows: the bidirectional controls (U+061C, U+200E–200F, U+202A–202E, U+2066–2069), the
/// zero-width space U+200B, the Mongolian vowel separator U+180E, the word joiner and invisible
/// operators U+2060–2064, the deprecated format controls U+206A–206F, the byte order mark U+FEFF,
/// the interlinear annotation controls U+FFF9–FFFB, and the tag block U+E0000–E007F (an emoji's
/// subdivision flag then shows as a plain black flag).
///
/// Kept on purpose, as text needs them: the zero-width joiners U+200C and U+200D (Persian and the
/// Indic scripts are shaped with them, emoji sequences joined), the soft hyphen U+00AD (a break
/// hint, harmless), and the Hangul fillers U+115F, U+1160 and U+3164 (letters Korean text uses).
fn invisible(c: char) -> bool {
    matches!(c,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        | '\u{200b}' | '\u{180e}' | '\u{2060}'..='\u{2064}' | '\u{206a}'..='\u{206f}'
        | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// The rest of an escape sequence after its ESC: a control sequence, a control string, or an
/// escape of intermediates and one final character; true when it ended at the ESC of another.
fn escape(chars: &mut Peekable<Chars<'_>>) -> bool {
    match chars.peek() {
        Some('[') => {
            chars.next();
            csi(chars);
            false
        }
        Some(']' | 'P' | 'X' | '^' | '_') => {
            chars.next();
            string(chars)
        }
        _ => {
            while chars
                .next_if(|c| ('\u{20}'..='\u{2f}').contains(c))
                .is_some()
            {}
            chars.next_if(|c| ('\u{30}'..='\u{7e}').contains(c));
            false
        }
    }
}

/// A control sequence's parameters and intermediates, then its final character.
fn csi(chars: &mut Peekable<Chars<'_>>) {
    while chars
        .next_if(|c| ('\u{20}'..='\u{3f}').contains(c))
        .is_some()
    {}
    chars.next_if(|c| ('\u{40}'..='\u{7e}').contains(c));
}

/// A control string (a title, a hyperlink) to its terminator, BEL or ST, and never past the end of
/// its line: one left open takes no more than that. True when an ESC that is no ST cut it short —
/// the start of another escape.
fn string(chars: &mut Peekable<Chars<'_>>) -> bool {
    while let Some(c) = chars.next_if(|c| !matches!(c, '\n' | '\r')) {
        match c {
            '\u{7}' | '\u{9c}' => return false,
            '\u{1b}' => return chars.next_if_eq(&'\\').is_none(),
            _ => {}
        }
    }
    false
}

#[cfg(test)]
#[path = "plain_proptests.rs"]
mod proptests;
#[cfg(test)]
#[path = "plain_tests.rs"]
mod tests;
