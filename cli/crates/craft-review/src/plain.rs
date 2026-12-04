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
/// which reorder what a terminal shows — a whitespace control (a tab, a newline) read as a space.
#[must_use]
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => escape(&mut chars),
            '\u{9b}' => csi(&mut chars),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => string(&mut chars),
            c if c.is_control() && c.is_whitespace() => out.push(' '),
            c if c.is_control() || bidi(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// Whether `c` is a bidirectional control: an embedding, override or isolate, a mark.
fn bidi(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{61c}')
}

/// The rest of an escape sequence after its ESC: a control sequence, a control string, or an
/// escape of intermediates and one final character.
fn escape(chars: &mut Peekable<Chars<'_>>) {
    match chars.peek() {
        Some('[') => {
            chars.next();
            csi(chars);
        }
        Some(']' | 'P' | 'X' | '^' | '_') => {
            chars.next();
            string(chars);
        }
        _ => {
            while chars
                .next_if(|c| ('\u{20}'..='\u{2f}').contains(c))
                .is_some()
            {}
            chars.next_if(|c| ('\u{30}'..='\u{7e}').contains(c));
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

/// A control string (a title, a hyperlink) to its terminator: BEL or ST.
fn string(chars: &mut Peekable<Chars<'_>>) {
    while let Some(c) = chars.next() {
        match c {
            '\u{7}' | '\u{9c}' => return,
            '\u{1b}' => {
                chars.next_if_eq(&'\\');
                return;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "plain_tests.rs"]
mod tests;
