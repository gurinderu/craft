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
