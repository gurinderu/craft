//! Two readings of a target's words beside the shared shell lexer: the quote-aware one finds a path
//! the lexer misses — one glued to `--flag=` or `x=`, a redirection's target, an unquoted
//! backquoted command — keeps a command substituted inside double quotes whole, and tells where a
//! quote left open starts; the plain one is read only from there, to find a path behind it.

use std::str::CharIndices;

use super::inner::enclosed;

/// What ends a word outside quotes, beside whitespace.
const SEPARATORS: [char; 9] = ['=', ';', '|', '&', '<', '>', '(', ')', '`'];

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

/// The words of `target` split at whitespace and at [`SEPARATORS`] outside quotes; single quotes
/// keep all to the next one, double quotes to the next unescaped one, and a backslash outside
/// single quotes keeps the next character — so `--file='/my runs/t.md'` gives `/my runs/t.md`.
pub(super) fn quoted_words(target: &str) -> Quoted {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut open = None;
    let mut chars = target.char_indices();
    while let Some((at, c)) = chars.next() {
        let closed = match c {
            '\'' => single_quoted(&mut chars, &mut word),
            '"' => double_quoted(target, &mut chars, &mut word),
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
            '$' if target.get(at + 1..).is_some_and(|r| r.starts_with('(')) => {
                substituted(target.get(at + 1..).unwrap_or_default())
            }
            '`' => backquoted(target.get(at + 1..).unwrap_or_default()),
            c => {
                word.push(c);
                continue;
            }
        };
        let Some(part) = part else {
            word.push_str(target.get(at..).unwrap_or_default());
            chars.for_each(drop);
            return false;
        };
        let len = part.chars().count();
        word.push(c);
        word.push_str(part);
        chars.by_ref().take(len).for_each(drop);
    }
    false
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

/// `rest`, the text after a `$` that opens a parenthesis, through the parenthesis that closes it;
/// `None` where it is never closed: [`enclosed`] then keeps all of it, and the closing parenthesis
/// would lie past the end.
fn substituted(rest: &str) -> Option<&str> {
    let inner = enclosed(rest.get(1..)?);
    rest.get(..inner.len() + 2)
}

/// `rest`, the text after an opening backquote, through the backquote that closes it, past those a
/// backslash escapes; `None` where it is never closed.
fn backquoted(rest: &str) -> Option<&str> {
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '`' => return rest.get(..=at),
            _ => {}
        }
    }
    None
}
