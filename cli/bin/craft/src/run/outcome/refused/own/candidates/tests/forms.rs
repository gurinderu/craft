use super::super::candidates;
use super::{SPACED, names};

/// A quoted path glued to `--flag=` or `x=`, behind a redirection, or in an unquoted backquoted
/// part is read whole, as the quote-aware split reads it.
#[test]
fn a_quoted_path_glued_redirected_or_backquoted_is_read_whole() {
    let targets = [
        format!("cat --file='{SPACED}'"),
        format!("x='{SPACED}'"),
        format!("cat < '{SPACED}'"),
        format!("cat <'{SPACED}'"),
        format!("echo `cat '{SPACED}'`"),
        format!("x=`cat '{SPACED}'`"),
    ];
    let missed: Vec<_> = targets.iter().filter(|t| !names(t, SPACED)).collect();
    assert!(missed.is_empty(), "missed: {missed:?}");
    for target in targets {
        assert!(
            !names(&target.replace(".md", ".md.bak"), SPACED),
            "{target}"
        );
    }
}

/// A command the quote-aware split alone finds substituted — the target of a redirection, which the
/// shell lexer makes no word — is read as a command.
#[test]
fn a_substitution_only_the_quote_aware_split_finds_is_read() {
    let target = format!("cat <\"$(cat '{SPACED}')\"");
    assert!(
        names(&target, SPACED),
        "{target}: {:?}",
        candidates(&target)
    );
}

/// A long flag before `-c` is not the flag `-c` is: `--norc` holds a `c` and names no command.
#[test]
fn a_long_flag_is_not_the_shells_c() {
    let target = format!("bash --norc -c \"cat '{SPACED}'\"");
    assert!(
        names(&target, SPACED),
        "{target}: {:?}",
        candidates(&target)
    );
}

/// `dash -c` runs its command string as the other shells do.
#[test]
fn dash_runs_its_command_string() {
    let target = format!("dash -c \"cat '{SPACED}'\"");
    assert!(
        names(&target, SPACED),
        "{target}: {:?}",
        candidates(&target)
    );
    assert!(!names(&format!("dash -c \"cat '{SPACED}.bak'\""), SPACED));
}

/// A quoted name with a space after the task's file's path is another file: only a quote left open
/// lets a plain split read the path out of it.
#[test]
fn a_quoted_name_that_opens_with_the_path_is_another_file() {
    let path = "/home/u/run/tasks/t.md";
    for target in [
        format!("cat '{path} backup'"),
        format!("cat \"{path} (copy)\""),
        format!("cat {path}\\ backup"),
        format!("echo \"$(date) '{path} backup\""),
    ] {
        assert!(!names(&target, path), "{target}: {:?}", candidates(&target));
    }
    assert!(names(&format!("grep don't {path}"), path));
    assert!(names(&format!("grep \"don {path}"), path));
}

/// `--` after a shell's `-c` ends its options: the command string is the word after it.
#[test]
fn a_shells_command_string_after_a_double_dash_is_read() {
    let target = format!("bash -c -- \"cat '{SPACED}'\"");
    assert!(
        names(&target, SPACED),
        "{target}: {:?}",
        candidates(&target)
    );
}

/// A substituted command ends at the parenthesis that closes its own, past those it opens.
#[test]
fn a_substitution_ends_at_its_own_closing_parenthesis() {
    let target = format!("echo \"$( (true) ; cat '{SPACED}')\"");
    assert!(
        names(&target, SPACED),
        "{target}: {:?}",
        candidates(&target)
    );
}

/// A quote left open lets the plain split read only what follows it: a name quoted whole before it
/// stays whole.
#[test]
fn only_the_text_after_a_quote_left_open_is_split_plainly() {
    let path = "/home/u/run/tasks/t.md";
    for target in [
        format!("cat \"{path} backup\" don't"),
        format!("cat '{path} (copy)' \"x"),
    ] {
        assert!(!names(&target, path), "{target}: {:?}", candidates(&target));
    }
    assert!(names(&format!("cat \"{path} backup\" don't {path}"), path));
}
