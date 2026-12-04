//! The commands inside a word or a simple command: a `$(…)` or backquoted part of a word, and the
//! command string a shell runs with `-c`.

/// The shells whose `-c` runs the word after it as a command.
const SHELLS: [&str; 4] = ["sh", "bash", "zsh", "dash"];

/// The commands a word substitutes: each `$(…)` — to its own closing parenthesis, the
/// parentheses inside it counted and those quoted inside it kept, or to the word's end where it is
/// never closed — and each backquoted part.
pub(super) fn substitutions(word: &str) -> impl Iterator<Item = String> + '_ {
    let enclosed = word
        .match_indices("$(")
        .filter_map(|(at, _)| word.get(at + 2..))
        .map(enclosed);
    let quoted = word.split('`').skip(1).step_by(2);
    enclosed.chain(quoted).map(str::to_owned)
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

/// The command string a shell named in a simple command's `words` runs with `-c`: the word after
/// the first short flag that holds `c`, past the shell's name, and past a `--` after that flag.
pub(super) fn shell_command(words: &[String]) -> Option<String> {
    let mut rest = words
        .iter()
        .skip_while(|w| !SHELLS.contains(&w.rsplit('/').next().unwrap_or(w)));
    rest.next()?;
    rest.by_ref()
        .find(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('c'))?;
    let next = rest.next()?;
    if next == "--" {
        return rest.next().cloned();
    }
    Some(next.clone())
}
