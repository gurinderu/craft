mod bounds;
mod corpus;
mod enclosed;
mod forms;
mod known;
mod shells;
mod split;

use super::candidates;

/// A path with a space in it, which a plain split cuts in two.
const SPACED: &str = "/home/u/my runs/run/tasks/t.md";

/// Whether `path` is one of `target`'s candidates.
fn names(target: &str, path: &str) -> bool {
    candidates(target).iter().any(|c| c == path)
}

/// A command substituted inside double quotes is read as a command, its quoted path one word.
#[test]
fn a_substitution_inside_double_quotes_is_read_as_a_command() {
    for target in [
        format!("x=\"$(cat '{SPACED}')\""),
        format!("echo \"$(cat '{SPACED}')\""),
        format!("echo \"`cat '{SPACED}'`\""),
        format!("echo \"$(head -1 \"$(echo '{SPACED}')\")\""),
        format!("echo \"the brief of this lens, read: $(cat '{SPACED}')\""),
    ] {
        assert!(
            names(&target, SPACED),
            "{target}: {:?}",
            candidates(&target)
        );
    }
}

/// A parenthesis quoted inside a substituted command does not end it.
#[test]
fn a_parenthesis_quoted_inside_a_substitution_does_not_end_it() {
    for parens in ["/home/u/my (old) runs/t.md", "/home/u/my old) runs/t.md"] {
        let target = format!("echo \"$(cat '{parens}')\"");
        assert!(
            names(&target, parens),
            "{target}: {:?}",
            candidates(&target)
        );
    }
}

/// The command string a shell runs with `-c` is read as a command.
#[test]
fn a_shells_command_string_is_read_as_a_command() {
    for target in [
        format!("bash -c \"cat '{SPACED}'\""),
        format!("/bin/sh -lc \"cat '{SPACED}'\""),
        format!("env zsh -e -c \"wc -l '{SPACED}'\""),
    ] {
        assert!(
            names(&target, SPACED),
            "{target}: {:?}",
            candidates(&target)
        );
    }
    assert!(!names(&format!("bash \"cat '{SPACED}'\""), SPACED));
}

/// A quote escaped inside double quotes is part of the word.
#[test]
fn an_escaped_quote_inside_double_quotes_is_part_of_the_word() {
    let quoted = "/home/u/a \"b\" c/t.md";
    assert!(names(r#"cat "/home/u/a \"b\" c/t.md""#, quoted));
}

/// A path behind an unbalanced quote is still found by the plain split.
#[test]
fn a_path_behind_an_unbalanced_quote_is_found() {
    assert!(names(
        "grep don't /home/u/run/tasks/t.md",
        "/home/u/run/tasks/t.md"
    ));
}

/// A file named after the task's, in any of these forms, is never the task's.
#[test]
fn a_file_named_after_it_is_never_it() {
    let bak = format!("{SPACED}.bak");
    for target in [
        format!("x=\"$(cat '{bak}')\""),
        format!("echo \"`cat '{bak}'`\""),
        format!("bash -c \"cat '{bak}'\""),
        format!("cat \"{bak}\""),
        format!("cat {}.tmp", SPACED.replace(' ', "\\ ")),
        format!("grep don't {bak}"),
    ] {
        assert!(!names(&target, SPACED), "{target}");
    }
}
