use super::super::candidates;
use super::super::inner::{backquoted_parts, enclosed};
use super::names;

/// A path, the text after a substitution that ends before it.
const PATH: &str = "/home/u/run/tasks/t.md";

/// The text after a substitution's closing parenthesis is not part of the command it substitutes,
/// past a parenthesis it opens and closes and past a quoted part: a quote opened after it does not
/// let a plain split read a name that opens with the path.
#[test]
fn the_text_after_a_substitution_is_not_its_command() {
    for target in [
        format!("echo \"$( (true) ) '{PATH} backup\""),
        format!("echo \"$(cat 'a') '{PATH} backup\""),
        format!("echo \"$(cat \\\"a\\\") '{PATH} backup\""),
    ] {
        assert!(!names(&target, PATH), "{target}: {:?}", candidates(&target));
    }
}

/// A substitution ends at its own closing parenthesis: one escaped, or quoted, does not end it — a
/// backslash escaping inside double quotes only —; one never closed, or a quote never closed,
/// leaves the rest whole.
#[test]
fn a_substitution_ends_at_its_own_closing_parenthesis() {
    assert_eq!(enclosed(r"cat a\) b) c"), r"cat a\) b");
    assert_eq!(enclosed(r#"cat "a\")" b) c"#), r#"cat "a\")" b"#);
    assert_eq!(enclosed("cat 'a) b' (c)) d"), "cat 'a) b' (c)");
    assert_eq!(enclosed(r"cat 'a\' b) c"), r"cat 'a\' b");
    assert_eq!(enclosed("cat 'a) b"), "cat 'a) b");
    assert_eq!(enclosed("cat (a"), "cat (a");
    assert_eq!(enclosed("a ((b) c) d) e"), "a ((b) c) d");
}

/// A word's backquoted parts: each to its own closing backquote, past those a backslash escapes and
/// with their escapes dropped, the next part opening only after it; a backquote a backslash escapes
/// opens none; one never closed runs to the word's end.
#[test]
fn a_words_backquoted_parts_end_at_their_own_backquotes() {
    assert_eq!(backquoted_parts(r"x \`y\` z"), Vec::<String>::new());
    assert_eq!(backquoted_parts(r"a `b \` c` d `e"), ["b ` c", "e"]);
    assert_eq!(backquoted_parts("a `b` c"), ["b"]);
    assert_eq!(backquoted_parts(r"`a\\\\b`"), [r"a\\b"]);
    assert_eq!(backquoted_parts(r"`a\\\$b`"), [r"a\$b"]);
}
