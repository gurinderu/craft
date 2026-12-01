//! Where a simple command's command stands (realm @nick/craft, node #838): past assignments and the
//! reserved words that open a compound command, and past a wrapper with its options, their values,
//! numbers and further wrappers. A word this misplaces is a miss the hook lets through.

use std::path::Path;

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
/// `gh` nor what a wrapper takes in front of its command.
fn wrapped(seg: &[String], at: usize) -> Option<usize> {
    let pairs = seg.get(at..).unwrap_or_default().windows(2);
    for (i, pair) in pairs.enumerate() {
        let [before, w] = pair else { return None };
        if is_gh(w) {
            return Some(at + i + 1);
        }
        let taken = wrapper(w)
            || assignment(w)
            || w.starts_with(|c: char| c == '-' || c.is_ascii_digit())
            || (before.starts_with('-') && !before.contains('='));
        if !taken {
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
