//! What an agent wrote, as a terminal may show it: its escape sequences and other control
//! characters dropped, a whitespace control read as a space, a carriage return starting the line
//! over — what it wrote reaches a run's answer, log and report (realm @nick/craft, node #858).

use std::iter::Peekable;
use std::str::Chars;

use craft_store::js::JsStr;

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

/// `text` as one plain line: [`plain`], its whitespace folded to single spaces and trimmed.
#[must_use]
pub fn line(text: &str) -> String {
    plain(text)
        .js_split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` with its escape sequences and control characters dropped — the bidirectional ones too,
/// which reorder what a terminal shows, and the invisible format characters — a whitespace control
/// (a tab, a newline) read as a space.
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

/// Whether `c` reorders or hides what a terminal shows: a bidirectional control (an embedding,
/// override or isolate, a mark), a zero-width space, a word joiner or invisible operator, the byte
/// order mark, a tag character. The zero-width joiners stay: emoji and scripts are spelled with
/// them.
fn invisible(c: char) -> bool {
    matches!(c,
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{61c}'
        | '\u{200b}' | '\u{2060}'..='\u{2064}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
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
#[path = "plain_tests.rs"]
mod tests;
