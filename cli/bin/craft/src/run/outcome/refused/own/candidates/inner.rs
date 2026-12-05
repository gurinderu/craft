//! The commands inside a word: its `$(…)` and backquoted parts.

/// The commands a word substitutes: each `$(…)` — to its own closing parenthesis, the
/// parentheses inside it counted and those quoted inside it kept, or to the word's end where it is
/// never closed — and each backquoted part ([`backquoted_parts`]).
pub(super) fn substitutions(word: &str) -> impl Iterator<Item = String> + '_ {
    word.match_indices("$(")
        .filter_map(|(at, _)| word.get(at + 2..))
        .map(|rest| enclosed(rest).to_owned())
        .chain(backquoted_parts(word))
}

/// The command each backquoted part of `word` runs: to its own closing backquote, past those a
/// backslash escapes, or to the word's end where it is never closed; a backslash before a
/// backquote, a `$` or a backslash dropped, as the shell drops it.
pub(super) fn backquoted_parts(word: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut chars = word.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '`' => {
                let rest = word.get(at + 1..).unwrap_or_default();
                let part = backquoted(rest).map_or(rest, |p| p.strip_suffix('`').unwrap_or(p));
                parts.push(unescaped(part));
                chars.by_ref().take(part.chars().count() + 1).for_each(drop);
            }
            _ => {}
        }
    }
    parts
}

/// `part` with a backslash before a backquote, a `$` or a backslash dropped, the character it
/// escapes kept as it is: `\\\\` gives `\\`.
fn unescaped(part: &str) -> String {
    let mut out = String::new();
    let mut chars = part.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(|e| matches!(e, '`' | '$' | '\\')) {
            out.extend(chars.next());
            continue;
        }
        out.push(c);
    }
    out
}

/// `rest`, the text after a `$` that opens a parenthesis, through the parenthesis that closes it;
/// `None` where it is never closed: [`enclosed`] then keeps all of it, and the closing parenthesis
/// would lie past the end.
pub(super) fn substituted(rest: &str) -> Option<&str> {
    let inner = enclosed(rest.get(1..)?);
    rest.get(..inner.len() + 2)
}

/// `rest`, the text after an opening backquote, through the backquote that closes it, past those a
/// backslash escapes; `None` where it is never closed.
pub(super) fn backquoted(rest: &str) -> Option<&str> {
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

/// `rest`, the text after a `$(`, up to the parenthesis that closes it.
pub(super) fn enclosed(rest: &str) -> &str {
    let mut depth = 0_usize;
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '\'' | '"' if !past_quote(&mut chars, c) => return rest,
            '(' => depth += 1,
            ')' if depth == 0 => return rest.get(..at).unwrap_or(rest),
            ')' => depth -= 1,
            _ => {}
        }
    }
    rest
}

/// `chars` past the quote `quote` that opened before them, a backslash inside double quotes keeping
/// the next character; whether the quote was closed.
fn past_quote(chars: &mut std::str::CharIndices<'_>, quote: char) -> bool {
    while let Some((_, c)) = chars.next() {
        if c == quote {
            return true;
        }
        if c == '\\' && quote == '"' {
            chars.next();
        }
    }
    false
}
