//! Where a simple command's command stands (realm @nick/craft, node #838): past assignments and the
//! reserved words that open a compound command, and past a wrapper with its options, the values of
//! those that take one, numbers and further wrappers. A word this misplaces is a miss the hook lets
//! through.

mod options;

use std::path::Path;

use options::valued;

/// Reserved words after which the next word is in command position again.
const RESERVED: [&str; 9] = [
    "do", "then", "else", "elif", "if", "while", "until", "!", "{",
];
/// Commands that run a command named later among their words, which is then in command position.
const WRAPPERS: [&str; 13] = [
    "rtk", "env", "command", "exec", "time", "nohup", "timeout", "nice", "ionice", "sudo", "doas",
    "stdbuf", "xargs",
];
/// A simple command whose command is `gh`: the words in front of it (assignments, reserved words,
/// wrappers and what they take), and its arguments.
pub fn gh_call(seg: &[String]) -> Option<(&[String], &[String])> {
    let first = seg
        .iter()
        .position(|w| !(assignment(w) || RESERVED.contains(&w.as_str())))?;
    let wrapper = seg.get(first).is_some_and(|w| wrapper(w));
    let at = if wrapper { wrapped(seg, first)? } else { first };
    let (front, call) = seg.split_at(at);
    let (name, args) = call.split_first()?;
    is_gh(name).then_some((front, args))
}

/// The command the wrapper at `at` runs, when it is `gh`: none at the first word that is neither
/// `gh` nor what a wrapper takes in front of its command — a further wrapper, an assignment, a
/// number, an option and the value of one that takes it; `--` ends the options.
fn wrapped(seg: &[String], at: usize) -> Option<usize> {
    let mut by = seg.get(at)?.as_str();
    let mut ended = false;
    let mut i = at + 1;
    while let Some(w) = seg.get(i) {
        if is_gh(w) {
            return Some(i);
        }
        i += 1;
        if wrapper(w) {
            (by, ended) = (w, false);
        } else if !ended && w == "--" {
            ended = true;
        } else if !ended && w.starts_with('-') {
            i += usize::from(valued(by, w));
        } else if !(assignment(w) || w.starts_with(|c: char| c.is_ascii_digit())) {
            return None;
        }
    }
    None
}

fn wrapper(w: &str) -> bool {
    WRAPPERS.contains(&w)
}

fn is_gh(w: &str) -> bool {
    Path::new(w).file_name().is_some_and(|n| n == "gh")
}

/// `NAME=value`, a shell variable's assignment.
fn assignment(w: &str) -> bool {
    w.split_once('=').is_some_and(|(name, _)| {
        name.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

#[cfg(test)]
#[path = "position_tests.rs"]
mod tests;
