use super::{
    block, escaped_line, escaped_lines, indented, line, lines, plain, shown, visible, visible_lines,
};

/// A control sequence — colour, cursor, a clear screen, the C1 form — leaves nothing behind.
#[test]
fn a_control_sequence_is_dropped_whole() {
    assert_eq!(plain("\u{1b}[31mred\u{1b}[0m"), "red");
    assert_eq!(plain("a\u{1b}[2J\u{1b}[1;1Hb"), "ab");
    assert_eq!(plain("a\u{1b}[?25lb"), "ab");
    assert_eq!(plain("a\u{9b}31mb"), "ab");
}

/// A control string — a title, a hyperlink — is dropped to its terminator, BEL or ST; one left
/// open takes the rest of the line.
#[test]
fn a_control_string_is_dropped_to_its_terminator() {
    assert_eq!(plain("done \u{1b}]0;x\u{7}here"), "done here");
    assert_eq!(
        plain("\u{1b}]8;;https://evil.example\u{1b}\\link\u{1b}]8;;\u{1b}\\"),
        "link"
    );
    assert_eq!(plain("a\u{9d}title\u{9c}b"), "ab");
    assert_eq!(plain("a\u{1b}]0;never closed"), "a");
}

/// An escape of one character, or of intermediates and a final, goes; one that stands before no
/// final leaves the text after it.
#[test]
fn a_short_escape_is_dropped() {
    assert_eq!(plain("a\u{1b}Mb"), "ab");
    assert_eq!(plain("a\u{1b}(Bb"), "ab");
    assert_eq!(plain("a\u{1b}é"), "aé");
}

/// A whitespace control reads as a space; any other control character goes.
#[test]
fn other_controls_go_and_whitespace_ones_are_spaces() {
    assert_eq!(plain("a\tb\nc"), "a b c");
    assert_eq!(plain("a\u{7}b\u{8}c\u{7f}d\u{85}e"), "abcd e");
}

/// A carriage return starts the line over: the last thing written on it is what is read.
#[test]
fn a_carriage_return_ends_a_line() {
    let all: Vec<String> = lines("10%\r100% done\r\nnext\n").collect();
    assert_eq!(all, ["10%", "100% done", "", "next", ""]);
    assert_eq!(
        lines(" \u{1b}[1mlast\u{1b}[0m \r").rfind(|l| !l.is_empty()),
        Some("last".to_owned())
    );
}

/// Of a line redrawn in place, a terminal leaves its last frame that says anything.
#[test]
fn a_line_redrawn_in_place_is_shown_by_its_last_frame() {
    let all: Vec<String> = shown("error: x\nworking 1\rworking 2\r\u{1b}[2K\r\n\nnext").collect();
    assert_eq!(all, ["error: x", "working 2", "", "next"]);
}

/// One line: plain, its whitespace folded.
#[test]
fn one_line_is_plain_and_folded() {
    assert_eq!(line(" a\u{1b}[31m\tb \r\n c\u{1b}]0;t\u{7} "), "a b c");
    assert_eq!(line("\u{1b}[2J \u{7}"), "");
}

/// A bidirectional control — an embedding, an override, an isolate, a mark — is dropped, so what
/// is read is what was written, in its order; the characters beside each range stay.
#[test]
fn a_bidirectional_control_is_dropped() {
    let controls = [
        '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}',
        '\u{2068}', '\u{2069}', '\u{200e}', '\u{200f}', '\u{61c}',
    ];
    for c in controls {
        assert_eq!(plain(&format!("a{c}b")), "ab", "{c:?}");
    }
    assert_eq!(plain("\u{202e}gnp.exe\u{202c}"), "gnp.exe");
    let kept = "\u{2029}\u{2065}\u{200d}\u{2010}\u{61b}\u{61d}";
    assert_eq!(plain(kept), kept);
}

/// A text of several lines keeps its line breaks, each line plain.
#[test]
fn a_block_keeps_its_lines_each_plain() {
    assert_eq!(
        block("a \u{1b}[31mred\u{1b}[0m\r\n\tb\u{1b}]0;t\u{7}\n\nc"),
        "a red \n b\n\nc"
    );
}

/// An ESC that cuts a control string short starts an escape of its own, dropped whole — never
/// left as `[31m` text — however many follow; a string left open takes no more than its line.
#[test]
fn a_control_string_cut_short_or_left_open_takes_no_more_than_its_own() {
    assert_eq!(plain("a\u{1b}]0;t\u{1b}[31mred\u{1b}[0m"), "ared");
    assert_eq!(plain("a\u{1b}]0;t\u{1b}[2Jb"), "ab");
    assert_eq!(plain("a\u{9d}t\u{1b}[1mb"), "ab");
    assert_eq!(plain("a\u{1b}]0;t\u{1b}]0;u\u{1b}]0;v\u{7}b"), "ab");
    let chained = "\u{1b}]0;".repeat(100_000);
    assert_eq!(plain(&format!("a{chained}\u{7}b")), "ab");
    assert_eq!(plain("a\u{1b}]0;never closed\nnext line"), "a next line");
    assert_eq!(plain("a\u{1b}]0;never closed\rnext"), "a next");
    assert_eq!(block("a\u{1b}]0;open\nnext\nlast"), "a\nnext\nlast");
}

/// The invisible format characters go — a zero-width space, a word joiner and the invisible
/// operators, the byte order mark, the tag characters — and the zero-width joiners stay, which
/// emoji and scripts are spelled with.
#[test]
fn an_invisible_format_character_is_dropped() {
    for c in [
        '\u{200b}',
        '\u{2060}',
        '\u{2061}',
        '\u{2062}',
        '\u{2063}',
        '\u{2064}',
        '\u{feff}',
        '\u{e0000}',
        '\u{e0001}',
        '\u{e0041}',
        '\u{e007f}',
    ] {
        assert_eq!(plain(&format!("a{c}b")), "ab", "{c:?}");
    }
    let family = "👨\u{200d}👩\u{200d}👧";
    assert_eq!(plain(family), family);
    assert_eq!(plain("نمی\u{200c}خواهم"), "نمی\u{200c}خواهم");
    let kept = "\u{200a}\u{2065}\u{e0080}\u{fefe}";
    assert_eq!(plain(kept), kept);
}

/// The rest of the dropped format characters — the Mongolian vowel separator, the deprecated
/// format controls, the interlinear annotation controls — go; the ones text needs stay: the soft
/// hyphen, the Hangul fillers, the zero-width joiners.
#[test]
fn the_format_characters_text_needs_stay_and_the_rest_go() {
    for c in [
        '\u{180e}', '\u{206a}', '\u{206b}', '\u{206c}', '\u{206d}', '\u{206e}', '\u{206f}',
        '\u{fff9}', '\u{fffa}', '\u{fffb}',
    ] {
        assert_eq!(plain(&format!("a{c}b")), "ab", "{c:?}");
    }
    for c in [
        '\u{ad}', '\u{115f}', '\u{1160}', '\u{3164}', '\u{200c}', '\u{200d}',
    ] {
        assert_eq!(plain(&format!("a{c}b")), format!("a{c}b"), "{c:?}");
    }
    let edges = "\u{180d}\u{180f}\u{2070}\u{fff8}\u{fffc}";
    assert_eq!(plain(edges), edges);
}

#[test]
fn an_escaped_line_folds_its_breaks_and_shows_what_it_hides_without_cutting_what_follows() {
    assert_eq!(
        escaped_line("a\n{\"type\":\"result\"}\ncraft: x\t "),
        r#"a {"type":"result"} craft: x"#
    );
    assert_eq!(escaped_line("a\u{9d}tail: cause"), r"a\u009dtail: cause");
    assert_eq!(escaped_line("a\u{1b}]8;;tail"), r"a\u001b]8;;tail");
    assert_eq!(
        escaped_line("\u{202e}x\u{200b}y\u{7f}"),
        r"\u202ex\u200by\u007f"
    );
    assert_eq!(
        escaped_line("\u{e0041}"),
        r"\udb40\udc41",
        "an astral one by its UTF-16 units"
    );
    assert_eq!(
        escaped_line("é 😀 \u{200d}"),
        "é 😀 \u{200d}",
        "text it needs stands"
    );
}

#[test]
fn escaped_lines_keep_each_break_and_indent_every_line_that_follows() {
    assert_eq!(
        escaped_lines("engines:\n- a r1\n{\"type\":\"result\"}\ncraft: x\u{9d}y"),
        "engines:\n  - a r1\n  {\"type\":\"result\"}\n  craft: x\\u009dy"
    );
    assert_eq!(escaped_lines("one"), "one");
}

#[test]
fn an_escaped_line_shows_every_control_but_a_break_or_a_tab_and_leaves_the_backslash() {
    assert_eq!(
        escaped_line("a\u{85}craft: x"),
        r"a\u0085craft: x",
        "NEL starts no line"
    );
    assert_eq!(
        escaped_line("a\rcraft: x"),
        r"a\u000dcraft: x",
        "CR draws over nothing"
    );
    assert_eq!(escaped_line("a\u{b}b\u{c}c"), r"a\u000bb\u000cc");
    assert_eq!(
        escaped_line(r#"C:\x "a\"b" \u0001"#),
        r#"C:\x "a\"b" \u0001"#,
        "a backslash stands as written: what it quotes, JSON-quoted already, is shown once"
    );
    assert_eq!(escaped_lines("a\u{85}b\nc"), "a\\u0085b\n  c");
}

/// A path the reviewed repository chose shows every byte that could steer a terminal — a
/// clipboard write, a screen clear, a carriage return, a line break that would forge a line of
/// its own — spelled, and drops none of them, so two such paths stay apart (realm @nick/craft,
/// node #884).
#[test]
fn a_repository_path_is_shown_with_every_control_spelled_and_nothing_dropped() {
    assert_eq!(
        visible("a\u{1b}]52;c;cHduZWQ=\u{7}b"),
        r"a\u001b]52;c;cHduZWQ=\u0007b"
    );
    assert_eq!(visible("x\u{1b}[2J.rs"), r"x\u001b[2J.rs");
    assert_eq!(visible("ok\rApprove"), r"ok\u000dApprove");
    assert_eq!(visible("b\n## Verdict\tx"), r"b\u000a## Verdict\u0009x");
    assert_eq!(visible("\u{202e}gnp.rs\u{9b}"), r"\u202egnp.rs\u009b");
    assert_eq!(visible("src/é 😀\u{200d}.rs"), "src/é 😀\u{200d}.rs");
    assert_ne!(visible("a\u{1b}b"), visible("a\u{7}b"));
    assert_eq!(
        visible_lines("one\u{1b}[2J\ntwo\r"),
        "one\\u001b[2J\ntwo\\u000d"
    );
}

/// What a host said over several lines, plain, every later line indented by four spaces as the
/// JavaScript drivers indent theirs (realm @nick/craft, node #884).
#[test]
fn indented_text_is_plain_and_indents_every_later_line_by_four() {
    assert_eq!(
        indented("a\u{1b}[31m\n## Verdict\n\n- [High] x"),
        "a\n    ## Verdict\n    \n    - [High] x"
    );
    assert_eq!(indented("one"), "one");
}
