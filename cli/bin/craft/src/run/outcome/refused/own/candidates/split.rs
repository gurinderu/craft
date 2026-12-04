//! Two readings of a target's words beside the shared shell lexer: the quote-aware one finds a path
//! the lexer misses — one glued to `--flag=` or `x=`, a redirection's target, an unquoted
//! backquoted command — and tells whether a quote in the target is left open; the plain one is read
//! only then, to find a path behind that quote.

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
    /// Whether a quote opened in the target is never closed.
    pub(super) open: bool,
}

/// The words of `target` split at whitespace and at [`SEPARATORS`] outside quotes; single quotes
/// keep all to the next one, double quotes to the next unescaped one, and a backslash outside
/// single quotes keeps the next character — so `--file='/my runs/t.md'` gives `/my runs/t.md`.
pub(super) fn quoted_words(target: &str) -> Quoted {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut open = false;
    let mut chars = target.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => open |= !single_quoted(&mut chars, &mut word),
            '"' => open |= !double_quoted(&mut chars, &mut word),
            '\\' => word.extend(chars.next()),
            c if c.is_whitespace() || SEPARATORS.contains(&c) => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    words.push(word);
    Quoted { words, open }
}

/// The rest of a single-quoted part of a word, onto `word`, past its closing quote; whether there
/// was one.
fn single_quoted(chars: &mut std::str::Chars<'_>, word: &mut String) -> bool {
    for c in chars.by_ref() {
        if c == '\'' {
            return true;
        }
        word.push(c);
    }
    false
}

/// The rest of a double-quoted part of a word, onto `word`, past its closing quote; whether there
/// was one.
fn double_quoted(chars: &mut std::str::Chars<'_>, word: &mut String) -> bool {
    while let Some(c) = chars.next() {
        match c {
            '"' => return true,
            '\\' => word.extend(chars.next()),
            c => word.push(c),
        }
    }
    false
}
