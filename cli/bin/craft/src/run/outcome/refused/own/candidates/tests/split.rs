use super::super::split::quoted_words;

fn words(target: &str) -> Vec<String> {
    quoted_words(target).words
}

/// Inside double quotes a backslash keeps only `"`, `\`, `$` and a backquote, and joins lines
/// before a newline; before anything else it stays.
#[test]
fn a_backslash_inside_double_quotes_keeps_what_bash_keeps() {
    assert_eq!(words(r#""a\ b""#), [r"a\ b"]);
    assert_eq!(words(r#""a\"b\\c\$d\`e""#), [r#"a"b\c$d`e"#]);
    assert_eq!(words("\"a\\\nb\""), ["ab"]);
    assert_eq!(words("\"a\\"), ["a\\"]);
}

/// A command substituted inside double quotes is kept as written to its own end, its quotes its
/// own; one never closed keeps the rest, and the double quote is left open.
#[test]
fn a_substitution_inside_double_quotes_is_kept_whole() {
    assert_eq!(
        words(r#"echo "$(cat "a b") c""#),
        ["echo", r#"$(cat "a b") c"#]
    );
    assert_eq!(
        words(r#"echo "`cat "a b"` c""#),
        ["echo", r#"`cat "a b"` c"#]
    );
    assert_eq!(
        words(r#"echo "`cat \` "a b"` c""#),
        ["echo", r#"`cat \` "a b"` c"#]
    );
    assert_eq!(words(r#"echo "$x (y)""#), ["echo", "$x (y)"]);
    for unclosed in [r#"echo "$(cat "a b" x"#, r#"echo "`cat "a b" x"#] {
        let quoted = quoted_words(unclosed);
        assert_eq!(quoted.open, Some(5), "{unclosed}");
        assert_eq!(
            quoted.words,
            ["echo", unclosed.get(6..).unwrap()],
            "{unclosed}"
        );
    }
}

/// The quote left open is the one the reading never closes, past those it does.
#[test]
fn the_quote_left_open_is_where_it_opens() {
    assert_eq!(quoted_words(r#"cat "a b" don't x"#).open, Some(13));
    assert_eq!(quoted_words(r#"cat 'a b' "x"#).open, Some(10));
    assert_eq!(quoted_words(r#"cat "a b" x"#).open, None);
}
