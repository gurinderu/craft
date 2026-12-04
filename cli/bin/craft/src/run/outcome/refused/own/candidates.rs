//! What a refused tool use's target may name a file by: the target whole, its words as the shared
//! shell lexer reads them ([`crate::shell`]) and as a quote-aware split reads them, past a quote
//! left open as a plain split does, and — read the same way — every command inside it, as many as a
//! bound allows (realm @nick/craft, node #857).

mod command_string;
mod inner;
mod split;

use std::collections::HashSet;

use crate::shell::segments;
use command_string::shell_command;
use inner::substitutions;
use split::{plain_words, quoted_words};

/// The most commands inside one target that are read, all depths together.
const MAX_INNER: usize = 32;

/// The most candidates the commands inside one target add; the target's own words, as many as it
/// has, are never cut.
const MAX_CANDIDATES: usize = 512;

/// Every string `target` may name a file by, each once, in a fixed order: for `target`, then for
/// each command inside it breadth first — a `$(…)` or backquoted part of a word as [`quoted_words`]
/// keeps it, the command string of `sh -c`, the first [`MAX_INNER`] of them, each once — the
/// command whole; each word of it as [`quoted_words`] reads it, which finds one glued to `--flag=`
/// or `x=` or behind a redirection, and keeps a backquoted part one word; as the shell lexer reads
/// it; and, from a quote left open in it onward, as [`plain_words`] reads it, which still finds a
/// path behind that quote — elsewhere a plain split would cut a quoted name with a space at it,
/// `'<prompt> backup'` naming `<prompt>`.
/// The commands inside add at most [`MAX_CANDIDATES`].
pub(super) fn candidates(target: &str) -> Vec<String> {
    let mut commands = vec![target.to_owned()];
    let mut found = Found::default();
    let mut at = 0;
    while let Some(command) = commands.get(at).cloned() {
        let quoted = quoted_words(&command);
        let segments = segments(&command);
        let substituted = quoted.words.iter().flat_map(|w| substitutions(w));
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
        if let Some(open) = quoted.open {
            found.add(room, plain_words(command.get(open..).unwrap_or_default()));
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
