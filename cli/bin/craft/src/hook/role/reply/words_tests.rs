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
fn a_redirection_and_its_target_make_no_word() {
    for (command, read) in [
        ("a 2>&1 b", vec!["a", "b"]),
        ("a >out b", vec!["a", "b"]),
        ("a>>out b", vec!["a", "b"]),
        ("a <in 12>err b", vec!["a", "b"]),
        ("a &>log b", vec!["a", "b"]),
        ("a &>>log b", vec!["a", "b"]),
        ("a >&2 b", vec!["a", "b"]),
        ("a <&- b", vec!["a", "b"]),
        ("a >| x b", vec!["a", "b"]),
        ("a <> x b", vec!["a", "b"]),
        ("a <<< 'x y' b", vec!["a", "b"]),
        ("a '2'>x b", vec!["a", "2", "b"]),
        ("a x2>y b", vec!["a", "x2", "b"]),
        ("a b>", vec!["a", "b"]),
    ] {
        assert_eq!(words(command), [read], "{command}");
    }
    assert_eq!(words("a > (b)"), [vec!["a"], vec!["b"]]);
}

#[test]
fn a_here_document_s_body_is_no_command() {
    assert_eq!(words("a <<E x\nb c\nE\nd"), [vec!["a", "x"], vec!["d"]]);
    assert_eq!(
        words("a <<-'E' <<\"F\"\n\tb\n\tE\nc\nF\nd"),
        [vec!["a"], vec!["d"]]
    );
    assert_eq!(words("a <<E\n E\nE \nb"), [vec!["a"]], "unended");
}

#[test]
fn a_comment_runs_to_the_end_of_its_line() {
    assert_eq!(
        words("a # b c\nd e#f '#' \\#g"),
        [vec!["a"], vec!["d", "e#f", "#", "#g"]]
    );
    assert_eq!(words("#a\n#b"), Vec::<Vec<String>>::new());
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

#[test]
fn an_arithmetic_expansion_is_one_word_and_its_shift_no_here_document() {
    assert_eq!(
        words("x=$((1<<2)) y\ngh pr comment 7"),
        [vec!["x=$((1<<2))", "y"], vec!["gh", "pr", "comment", "7"]]
    );
    assert_eq!(
        words("echo $(( (1 << 2) > 3 ))>out; a"),
        [vec!["echo", "$(( (1 << 2) > 3 ))"], vec!["a"]]
    );
    assert_eq!(words("a $((1<<2"), [vec!["a", "$((1<<2"]]);
    assert_eq!(words("a $(b) $c"), [vec!["a", "$"], vec!["b"], vec!["$c"]]);
}
