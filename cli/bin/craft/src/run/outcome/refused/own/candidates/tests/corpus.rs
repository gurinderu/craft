//! Every name in every quoting at every position the readings know: the task's file is found, and a
//! file whose name opens with its path — after a space, a parenthesis or a suffix — never is.

use super::super::candidates;
use super::SPACED;

/// The task's file, its path without a space.
pub(super) const PLAIN: &str = "/home/u/run/tasks/t.md";

/// What a name that opens with the task's path may go on with.
const SUFFIXES: [&str; 4] = [" backup", " (copy)", ".bak", "'s copy"];

/// `name` in single quotes.
pub(super) fn single(name: &str) -> String {
    format!("'{}'", name.replace('\'', r"'\''"))
}

/// `name` in double quotes.
fn double(name: &str) -> String {
    format!("\"{}\"", in_double(name))
}

/// `name` with each character a shell reads apart escaped.
fn escaped(name: &str) -> String {
    name.chars().fold(String::new(), |mut out, c| {
        if " ()'\"\\$`;&|<>".contains(c) {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

/// `text` as written inside double quotes.
fn in_double(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if "\\\"$`".contains(c) {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

/// `text` as written inside backquotes.
fn in_backquotes(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if "\\$`".contains(c) {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

/// The commands a word `w` is read at.
fn positions(w: &str) -> Vec<String> {
    vec![
        format!("cat {w}"),
        format!("cat --file={w}"),
        format!("x={w}"),
        format!("cat <{w}"),
        format!("cat < {w}"),
        format!("cat {w} | head -1"),
        format!("echo \"$(cat {w})\""),
        format!("x=\"$(cat {w})\""),
        format!("echo `cat {w}`"),
        format!("echo \"`cat {w}`\""),
        format!("echo \"$(head -1 \"$(echo {w})\")\""),
        format!("bash -c \"cat {}\"", in_double(w)),
        format!("bash -c {}", single(&format!("cat {w}"))),
        format!("echo \"$(bash -c {})\"", single(&format!("cat {w}"))),
        format!("echo `bash -c {}`", single(&format!("cat {w}"))),
        format!("echo `/bin/bash -c {}`", single(&format!("cat {w}"))),
        format!(
            "echo `bash -c {}`",
            in_backquotes(&escaped(&format!("cat {w}")))
        ),
    ]
    .into_iter()
    .chain(
        SHELL_OPTIONS
            .iter()
            .map(|options| format!("bash {options} {}", single(&format!("cat {w}")))),
    )
    .chain(
        BEFORE_SHELL
            .iter()
            .map(|before| format!("{before} bash -c {}", single(&format!("cat {w}")))),
    )
    .collect()
}

/// What may stand before a shell in its simple command: a backquote quoted; a backquoted part whose
/// last word is a shell's name, which the shared lexer reads glued to the closing backquote and so
/// as no shell; one the shared lexer cuts at its `|`. A backquoted part that runs a shell of its own
/// is a known miss (`known.rs`).
const BEFORE_SHELL: [&str; 3] = [
    "X='`'",
    "X=`command -v sh`",
    "V=`git rev-parse HEAD | cut -c1-7`",
];

/// The options a shell may be given around `-c`, before its command string.
const SHELL_OPTIONS: [&str; 8] = [
    "+c",
    "-c -x",
    "-xc",
    "-e -c",
    "-o pipefail -c",
    "-c -o pipefail",
    "--rcfile /dev/null +x -lc",
    "-O extglob -c --",
];

/// The commands that write `name`, in each quoting at each position.
fn written(name: &str) -> Vec<String> {
    quotings(name).iter().flat_map(|w| positions(w)).collect()
}

/// `name` in each quoting.
fn quotings(name: &str) -> [String; 3] {
    [single(name), double(name), escaped(name)]
}

/// A shell run inside backquotes whose command string escapes its quotes as backquotes ask:
/// the task's file is found there, but the shared lexer misreads those escapes when it reads the
/// shell as a command of the outer one, so a name that opens with the path is taken for it — a
/// known class, deferred (realm @nick/craft, node #885) and pinned in `known.rs`, so here it is
/// held to the first half only.
pub(super) fn in_backquoted_shell(w: &str) -> String {
    format!(
        "echo `/bin/bash -c -o pipefail {}`",
        in_backquotes(&single(&format!("cat {w}")))
    )
}

#[test]
fn the_tasks_file_is_found_in_every_quoting_at_every_position() {
    let missed: Vec<String> = [PLAIN, SPACED]
        .iter()
        .flat_map(|path| {
            written(path)
                .into_iter()
                .chain(quotings(path).map(|w| in_backquoted_shell(&w)))
                .map(move |t| (*path, t))
        })
        .filter(|(path, t)| !candidates(t).iter().any(|c| c == path))
        .map(|(_, t)| t)
        .collect();
    assert!(missed.is_empty(), "missed: {missed:#?}");
}

#[test]
fn a_name_that_opens_with_its_path_is_never_it() {
    let named: Vec<String> = [PLAIN, SPACED]
        .iter()
        .flat_map(|path| {
            SUFFIXES.iter().flat_map(move |suffix| {
                written(&format!("{path}{suffix}"))
                    .into_iter()
                    .map(move |t| (*path, t))
            })
        })
        .filter(|(path, t)| candidates(t).iter().any(|c| c == path))
        .map(|(_, t)| t)
        .collect();
    assert!(named.is_empty(), "named: {named:#?}");
}
