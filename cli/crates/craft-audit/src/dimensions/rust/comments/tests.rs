use super::without_line_comments;

fn cut(text: &str) -> String {
    without_line_comments(text)
}

#[test]
fn a_line_comment_is_cut_to_its_line_end_a_lone_slash_is_code() {
    assert_eq!(cut("a // b\nc // d\ne"), "a \nc \ne");
    assert_eq!(cut("x // y"), "x ");
    assert_eq!(cut("a / b // c"), "a / b ");
    assert_eq!(cut("é // c"), "é ");
}

#[test]
fn a_string_keeps_its_slashes_and_its_escapes_skip_one_character() {
    assert_eq!(cut(r#"s = "http://x"; t // c"#), r#"s = "http://x"; t "#);
    assert_eq!(cut(r#""a\"//b" // c"#), r#""a\"//b" "#);
    assert_eq!(cut(r#""a\\" // c"#), r#""a\\" "#);
    assert_eq!(cut(r#"x = "a\"//b" // c"#), r#"x = "a\"//b" "#);
    assert_eq!(cut(r#""abc // d"#), r#""abc // d"#, "unclosed: kept");
}

#[test]
fn a_char_literal_is_not_a_string_and_a_lifetime_is_not_a_char() {
    assert_eq!(cut(r#"'"' // c"#), r#"'"' "#);
    assert_eq!(cut(r#"ab '\"' // c"#), r#"ab '\"' "#);
    assert_eq!(cut(r"ab '\'' // c"), r"ab '\'' ");
    assert_eq!(cut(r#"['\'','"'] // c"#), r#"['\'','"'] "#);
    assert_eq!(cut(r#"['"','"'] // c"#), r#"['"','"'] "#);
    assert_eq!(cut(r#"'x'"'//" // c"#), r#"'x'"'//" "#);
    assert_eq!(cut(r#"'é' '"' // c"#), r#"'é' '"' "#);
    assert_eq!(cut("fn f<'a>(x: &'a u8) // c"), "fn f<'a>(x: &'a u8) ");
    assert_eq!(cut("x '"), "x '");
    assert_eq!(cut(r"ab '\x // c"), r"ab '\x ");
}

#[test]
fn a_raw_string_ends_at_its_own_hashes_and_takes_no_escape() {
    assert_eq!(cut(r#"r"\" x // c"#), r#"r"\" x "#);
    assert_eq!(cut(r#"y = br"\" x // c"#), r#"y = br"\" x "#);
    assert_eq!(cut(r##"r#"a"//"# x // c"##), r##"r#"a"//"# x "##);
    assert_eq!(cut(r##"r#"#"# x // c"##), r##"r#"#"# x "##);
    assert_eq!(cut(r###"r##"a"#b"## x // c"###), r###"r##"a"#b"## x "###);
    assert_eq!(cut(r#"r#"abc // d"#), r#"r#"abc // d"#, "unclosed: kept");
}

#[test]
fn an_r_or_br_ending_a_name_opens_no_raw_string() {
    assert_eq!(cut(r#"xr"\" // c"#), r#"xr"\" // c"#);
    assert_eq!(cut(r#"xbr"\" // c"#), r#"xbr"\" // c"#);
    assert_eq!(cut(r#"_r"\" // c"#), r#"_r"\" // c"#);
}
