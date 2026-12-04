//! Two readings of a target's words beside the shared shell lexer: each finds a path it misses —
//! one glued to `--flag=` or `x=`, a redirection's target, an unquoted backquoted command, one
//! behind an unbalanced quote.

/// What ends a word outside quotes, beside whitespace.
const SEPARATORS: [char; 9] = ['=', ';', '|', '&', '<', '>', '(', ')', '`'];

/// `target` split at whitespace and a shell's separators, each part out of its quotes and
/// parentheses.
pub(super) fn plain_words(target: &str) -> impl Iterator<Item = String> {
    target
        .split(|c: char| c.is_whitespace() || matches!(c, '=' | ';' | '|' | '&' | '<' | '>'))
        .map(|w| w.trim_matches(|c| matches!(c, '\'' | '"' | '`' | '(' | ')')))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
}

/// The words of `target` split at whitespace and at [`SEPARATORS`] outside quotes; single quotes
/// keep all to the next one, double quotes to the next unescaped one, and a backslash outside
/// single quotes keeps the next character — so `--file='/my runs/t.md'` gives `/my runs/t.md`.
pub(super) fn quoted_words(target: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut chars = target.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => word.extend(chars.by_ref().take_while(|&q| q != '\'')),
            '"' => double_quoted(&mut chars, &mut word),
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
    words
}

/// The rest of a double-quoted part of a word, onto `word`, past its closing quote.
fn double_quoted(chars: &mut std::str::Chars<'_>, word: &mut String) {
    while let Some(c) = chars.next() {
        match c {
            '"' => return,
            '\\' => word.extend(chars.next()),
            c => word.push(c),
        }
    }
}
