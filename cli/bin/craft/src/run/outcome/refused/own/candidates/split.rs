//! Two readings of a target's words beside the shared shell lexer: the quote-aware one finds a path
//! the lexer misses — one glued to `--flag=` or `x=`, a redirection's target — keeps a backquoted
//! part, quoted or not, and a `$(…)` part inside double quotes one word as written, for its command
//! to be read apart (an unquoted `$(…)` it splits at its parentheses, which the lexer cuts at too),
//! and tells where a quote left open starts; the plain one is read only from there, to find a path
//! behind it.

use std::str::CharIndices;

use super::inner::{backquoted, substituted};

/// What ends a word outside quotes, beside whitespace.
const SEPARATORS: [char; 8] = ['=', ';', '|', '&', '<', '>', '(', ')'];

/// `target` split at whitespace and a shell's separators, each part out of its quotes and
/// parentheses: a quote, here, holds no space.
pub(super) fn plain_words(target: &str) -> impl Iterator<Item = String> {
    target
        .split(|c: char| c.is_whitespace() || matches!(c, '=' | ';' | '|' | '&' | '<' | '>'))
        .map(|w| w.trim_matches(|c| matches!(c, '\'' | '"' | '`' | '(' | ')')))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
}

/// A target's words as [`quoted_words`] reads them.
pub(super) struct Quoted {
    pub(super) words: Vec<String>,
    /// Where the quote that is never closed opens, if one is.
    pub(super) open: Option<usize>,
}

/// The words of `target` split at whitespace and at [`SEPARATORS`] outside quotes — so
/// `--file='/my runs/t.md'` gives `/my runs/t.md`: single quotes keep all to the next one, a
/// backslash outside quotes keeps the next character, double quotes keep what
/// [`double_quoted`] does, and a backquoted part is kept as written to its own end.
pub(super) fn quoted_words(target: &str) -> Quoted {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut open = None;
    let mut chars = target.char_indices();
    while let Some((at, c)) = chars.next() {
        let closed = match c {
            '\'' => single_quoted(&mut chars, &mut word),
            '"' => double_quoted(target, &mut chars, &mut word),
            '`' => kept(
                target,
                at,
                backquoted(rest(target, at)),
                &mut chars,
                &mut word,
            ),
            '\\' => {
                word.extend(chars.next().map(|(_, e)| e));
                true
            }
            c if c.is_whitespace() || SEPARATORS.contains(&c) => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                true
            }
            c => {
                word.push(c);
                true
            }
        };
        if !closed {
            open = Some(at);
        }
    }
    words.push(word);
    Quoted { words, open }
}

/// The rest of a single-quoted part of a word, onto `word`, past its closing quote; whether there
/// was one.
fn single_quoted(chars: &mut CharIndices<'_>, word: &mut String) -> bool {
    for (_, c) in chars.by_ref() {
        if c == '\'' {
            return true;
        }
        word.push(c);
    }
    false
}

/// The rest of a double-quoted part of a word in `target`, onto `word`, past its closing quote;
/// whether there was one. A backslash keeps only `"`, `\`, `$` and a backquote, and joins lines
/// before a newline; a `$(…)` or backquoted part is kept as written to its own end, its quotes its
/// own.
fn double_quoted(target: &str, chars: &mut CharIndices<'_>, word: &mut String) -> bool {
    while let Some((at, c)) = chars.next() {
        let part = match c {
            '"' => return true,
            '\\' => {
                escaped(chars.next().map(|(_, e)| e), word);
                continue;
            }
            '$' if rest(target, at).starts_with('(') => substituted(rest(target, at)),
            '`' => backquoted(rest(target, at)),
            c => {
                word.push(c);
                continue;
            }
        };
        if !kept(target, at, part, chars, word) {
            return false;
        }
    }
    false
}

/// The text of `target` after the character at `at`.
fn rest(target: &str, at: usize) -> &str {
    target.get(at + 1..).unwrap_or_default()
}

/// The part of `target` that opens at `at` and runs through `part`, onto `word` as written, `chars`
/// past it; where it is never closed (`part` is `None`), all the rest, and `false`.
fn kept(
    target: &str,
    at: usize,
    part: Option<&str>,
    chars: &mut CharIndices<'_>,
    word: &mut String,
) -> bool {
    let Some(part) = part else {
        word.push_str(target.get(at..).unwrap_or_default());
        chars.for_each(drop);
        return false;
    };
    word.push_str(target.get(at..=at).unwrap_or_default());
    word.push_str(part);
    chars.by_ref().take(part.chars().count()).for_each(drop);
    true
}

/// What a backslash inside double quotes keeps of `next` and itself, onto `word`.
fn escaped(next: Option<char>, word: &mut String) {
    match next {
        Some('\n') => {}
        Some(e) if matches!(e, '"' | '\\' | '$' | '`') => word.push(e),
        Some(e) => {
            word.push('\\');
            word.push(e);
        }
        None => word.push('\\'),
    }
}
