use super::{lines, plain};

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
