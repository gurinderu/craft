//! What the readings get wrong today, deferred (realm @nick/craft, node #885): the shared lexer
//! does not know backquotes, so a shell run inside them is misread as a command of the outer one.
//! Each test holds the wrong answer as it stands, so a change to it is seen and this file updated.

use super::super::candidates;
use super::SPACED;
use super::corpus::{PLAIN, in_backquoted_shell, single};

/// A backquoted part that runs a shell of its own before the shell that reads the task's file: the
/// lexer takes the first shell's name it meets, inside the backquotes, and never reads the second.
#[test]
fn a_shell_after_a_backquoted_shell_is_missed() {
    for path in [PLAIN, SPACED] {
        let target = format!(
            "X=`/bin/sh -c true` bash -c {}",
            single(&format!("cat {}", single(path)))
        );
        assert!(
            !candidates(&target).iter().any(|c| c == path),
            "now found, update #885 and this test: {target}"
        );
    }
}

/// A shell inside backquotes whose command string escapes its quotes as backquotes ask: a name that
/// opens with the task's path after a space is taken for it, the lexer reading the doubled escapes.
#[test]
fn a_name_after_a_backquoted_shells_doubled_escapes_is_taken() {
    for suffix in [" backup", " (copy)"] {
        let target = in_backquoted_shell(&single(&format!("{PLAIN}{suffix}")));
        assert!(
            candidates(&target).iter().any(|c| c == PLAIN),
            "no longer taken, update #885 and this test: {target}"
        );
    }
}
