//! What a refused tool use's target may name a file by: the target whole, its words as the shared
//! shell lexer reads them ([`crate::shell`]) and as a plain split reads them, and — read the same
//! way — every command inside it (realm @nick/craft, node #857).

use crate::shell::segments;

/// The shells whose `-c` runs the word after it as a command.
const SHELLS: [&str; 4] = ["sh", "bash", "zsh", "dash"];

/// Every string `target` may name a file by: `target` whole; each word of it as the shell lexer
/// reads it; each word of it as [`plain_words`] reads it, which still finds a path behind an
/// unbalanced quote or a redirection; and, read the same way, each command inside it — a `$(…)` or
/// backquoted part of a word, the command string of `sh -c`. Each inner command is shorter than the
/// target it is in, so the reading ends.
pub(super) fn candidates(target: &str) -> Vec<String> {
    let mut out = vec![target.trim().to_owned()];
    out.extend(plain_words(target));
    for words in segments(target) {
        let inner = words
            .iter()
            .flat_map(|w| substitutions(w))
            .chain(shell_command(&words));
        for command in inner.collect::<Vec<_>>() {
            out.extend(candidates(&command));
        }
        out.extend(words);
    }
    out
}

/// `target` split at whitespace and a shell's separators, each part out of its quotes and
/// parentheses.
fn plain_words(target: &str) -> impl Iterator<Item = String> {
    target
        .split(|c: char| c.is_whitespace() || matches!(c, '=' | ';' | '|' | '&' | '<' | '>'))
        .map(|w| w.trim_matches(|c| matches!(c, '\'' | '"' | '`' | '(' | ')')))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
}

/// The commands a word substitutes: what follows each `$(` — the shell lexer ends it at its
/// unquoted closing parenthesis, one inside quotes kept — and each backquoted part.
fn substitutions(word: &str) -> Vec<String> {
    let mut found: Vec<String> = word
        .match_indices("$(")
        .filter_map(|(at, _)| word.get(at + 2..))
        .map(str::to_owned)
        .collect();
    found.extend(word.split('`').skip(1).step_by(2).map(str::to_owned));
    found
}

/// The command string a shell named in a simple command's `words` runs with `-c`: the word after
/// the first short flag that holds `c`, past the shell's name.
fn shell_command(words: &[String]) -> Option<String> {
    let mut rest = words
        .iter()
        .skip_while(|w| !SHELLS.contains(&w.rsplit('/').next().unwrap_or(w)));
    rest.next()?;
    rest.by_ref()
        .find(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('c'))?;
    rest.next().cloned()
}

#[cfg(test)]
#[path = "candidates_tests.rs"]
mod tests;
