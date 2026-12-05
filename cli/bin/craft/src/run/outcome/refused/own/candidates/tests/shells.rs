use super::super::candidates;
use super::{SPACED, names};

/// A shell's command string is the first word past its options that is no option, read only where
/// a short option held `c`, after `-` or `+`: never a script's name. A backquoted part closed before
/// the shell's name leaves it a shell the lexer reads.
#[test]
fn a_shells_command_string_is_its_first_operand_after_c() {
    for target in [
        format!("bash -c - \"cat '{SPACED}'\""),
        format!("dash -ec \"cat '{SPACED}'\""),
        format!("bash +c \"cat '{SPACED}'\""),
        format!("X=`echo a` bash -c \"cat '{SPACED}'\""),
    ] {
        assert!(
            names(&target, SPACED),
            "{target}: {:?}",
            candidates(&target)
        );
    }
    for target in [
        format!("bash x.sh -c \"cat '{SPACED}'\""),
        format!("bash -o c \"cat '{SPACED}'\""),
        format!("bash -- -c \"cat '{SPACED}'\""),
    ] {
        assert!(
            !names(&target, SPACED),
            "{target}: {:?}",
            candidates(&target)
        );
    }
}

/// A backquoted part ends at its own closing backquote, past those a backslash escapes, and a
/// backquote escaped inside it opens one more level.
#[test]
fn a_backquoted_part_ends_past_its_escaped_backquotes() {
    for target in [
        format!("echo `echo \\`cat '{SPACED}'\\``"),
        format!("echo \"`echo \\`cat '{SPACED}'\\``\""),
    ] {
        assert!(
            names(&target, SPACED),
            "{target}: {:?}",
            candidates(&target)
        );
    }
}
