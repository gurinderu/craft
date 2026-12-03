//! A shell command's words, as far as the PR-reply check needs them: the shared lexer's simple
//! commands ([`crate::shell`]), and a word read as `gh` reads a flag. A word it reads wrong is a
//! miss the hook lets through, or a hit that only costs a question to GitHub.

pub use crate::shell::segments;

/// A word as an option of `gh`'s flag parser reads it: the flag and the value written into it —
/// `--name=value`, a short flag's `-Xvalue` or `-X=value` when `valued` names the short flag.
pub fn flag<'a>(w: &'a str, valued: &[&str]) -> (&'a str, Option<&'a str>) {
    if w.starts_with("--") {
        return match w.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (w, None),
        };
    }
    match w.get(..2).filter(|f| valued.contains(f)) {
        Some(short) => {
            let rest = w.get(2..).filter(|r| !r.is_empty());
            (short, rest.map(|r| r.strip_prefix('=').unwrap_or(r)))
        }
        None => (w, None),
    }
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
