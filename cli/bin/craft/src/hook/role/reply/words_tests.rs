use super::{flag, segments};

fn words(command: &str) -> Vec<Vec<String>> {
    segments(command)
}

#[test]
fn quotes_are_removed_and_escapes_kept_as_the_shell_keeps_them() {
    assert_eq!(
        words(r#"a "b \"c\" \\d \x $e" 'f "g' h\ i '' j"#),
        [vec!["a", r#"b "c" \d \x $e"#, r#"f "g"#, "h i", "", "j"]]
    );
}

#[test]
fn separators_cut_simple_commands_and_a_joined_line_makes_no_word() {
    assert_eq!(
        words("a b; c && d | e\nf (g) & h"),
        [
            vec!["a", "b"],
            vec!["c"],
            vec!["d"],
            vec!["e"],
            vec!["f"],
            vec!["g"],
            vec!["h"]
        ]
    );
    assert_eq!(words("a \\\n b\\;c"), [vec!["a", "b;c"]]);
    assert_eq!(words("a 'unclosed b"), [vec!["a", "unclosed b"]]);
    assert_eq!(words(" \t "), Vec::<Vec<String>>::new());
}

#[test]
fn a_flag_reads_its_value_written_in_as_gh_does() {
    let valued = ["-X", "-f"];
    for (w, read) in [
        ("--method=POST", ("--method", Some("POST"))),
        ("--body=a=b", ("--body", Some("a=b"))),
        ("--paginate", ("--paginate", None)),
        ("-XPOST", ("-X", Some("POST"))),
        ("-X=POST", ("-X", Some("POST"))),
        ("-fbody=x", ("-f", Some("body=x"))),
        ("-X", ("-X", None)),
        ("-i", ("-i", None)),
        ("-iv", ("-iv", None)),
        ("-", ("-", None)),
    ] {
        assert_eq!(flag(w, &valued), read, "{w}");
    }
}
