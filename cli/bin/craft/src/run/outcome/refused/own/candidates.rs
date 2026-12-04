//! What a refused tool use's target may name a file by: the target whole, its words as the shared
//! shell lexer reads them ([`crate::shell`]) and as two plain splits read them, and — read the same
//! way — every command inside it, as many as a bound allows (realm @nick/craft, node #857).

mod inner;
mod split;

use std::collections::HashSet;

use crate::shell::segments;
use inner::{shell_command, substitutions};
use split::{plain_words, quoted_words};

/// The most commands inside one target that are read, all depths together.
const MAX_INNER: usize = 32;

/// The most candidates the commands inside one target add; the target's own words, as many as it
/// has, are never cut.
const MAX_CANDIDATES: usize = 512;

/// Every string `target` may name a file by, each once, in a fixed order: for `target`, then for
/// each command inside it breadth first — a `$(…)` or backquoted part of a word, the command string
/// of `sh -c`, the first [`MAX_INNER`] of them, each once — the command whole; each word of it as
/// [`quoted_words`] reads it, which finds one glued to `--flag=` or `x=`, behind a redirection or in
/// an unquoted backquoted part; as the shell lexer reads it; and, only where a quote in it is left
/// open, as [`plain_words`] reads it, which still finds a path behind that quote — elsewhere a
/// plain split would cut a quoted name with a space at it, `'<prompt> backup'` naming `<prompt>`.
/// The commands inside add at most [`MAX_CANDIDATES`].
pub(super) fn candidates(target: &str) -> Vec<String> {
    let mut commands = vec![target.to_owned()];
    let mut found = Found::default();
    let mut at = 0;
    while let Some(command) = commands.get(at).cloned() {
        let quoted = quoted_words(&command);
        let segments = segments(&command);
        let substituted = quoted
            .words
            .iter()
            .chain(segments.iter().flatten())
            .flat_map(|w| substitutions(w));
        let run = segments.iter().filter_map(|words| shell_command(words));
        for inner in substituted.chain(run) {
            if commands.len() > MAX_INNER {
                break;
            }
            if !commands.contains(&inner) {
                commands.push(inner);
            }
        }
        let room = if at == 0 { usize::MAX } else { MAX_CANDIDATES };
        found.add(room, [command.trim().to_owned()]);
        found.add(room, quoted.words);
        found.add(room, segments.into_iter().flatten());
        if quoted.open {
            found.add(room, plain_words(&command));
        }
        if at == 0 {
            found.own = found.out.len();
        }
        at += 1;
    }
    found.out
}

/// The candidates so far, each once; `own`, how many of them are the target's own.
#[derive(Default)]
struct Found {
    out: Vec<String>,
    seen: HashSet<String>,
    own: usize,
}

impl Found {
    /// `words` not yet found, while the commands inside have added fewer than `room`.
    fn add(&mut self, room: usize, words: impl IntoIterator<Item = String>) {
        for word in words {
            if self.out.len() - self.own >= room {
                return;
            }
            if self.seen.insert(word.clone()) {
                self.out.push(word);
            }
        }
    }
}

#[cfg(test)]
mod tests;
