use proptest::prelude::*;

use super::line;

/// Every character a line must not carry though it is no control: written out here, as the ones that
/// reorder or hide what a terminal shows.
const HIDDEN: [(char, char); 11] = [
    ('\u{61c}', '\u{61c}'),
    ('\u{180e}', '\u{180e}'),
    ('\u{200b}', '\u{200b}'),
    ('\u{200e}', '\u{200f}'),
    ('\u{202a}', '\u{202e}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{2069}'),
    ('\u{206a}', '\u{206f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{fff9}', '\u{fffb}'),
    ('\u{e0000}', '\u{e007f}'),
];

fn hides(c: char) -> bool {
    c.is_control() || HIDDEN.iter().any(|&(from, to)| (from..=to).contains(&c))
}

fn hidden() -> impl Strategy<Value = String> {
    prop::sample::select(HIDDEN.to_vec())
        .prop_flat_map(|(from, to)| u32::from(from)..=u32::from(to))
        .prop_filter_map("a character", |c| char::from_u32(c).map(String::from))
}

/// What says nothing on a line: dropped whole, the text around it joined.
fn dropped() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => hidden(),
        1 => Just("\x1b[31m".to_owned()),
        1 => Just("\x1b]0;title\x07".to_owned()),
        1 => Just("\x1b]8;;https://example.com\x1b\\".to_owned()),
        1 => Just("\u{9b}31m".to_owned()),
        1 => Just("\u{9d}osc\u{9c}".to_owned()),
        1 => Just("\u{0}\u{7}\u{7f}".to_owned()),
    ]
}

fn space() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(" ".to_owned()),
        Just("\r\n\t ".to_owned()),
        Just("\u{a0}".to_owned()),
    ]
}

/// A piece of text and what a line must show of it: itself, a space, or nothing.
fn piece() -> impl Strategy<Value = (String, String)> {
    prop_oneof![
        // The joiners and the soft hyphen are text, kept on purpose.
        "[a-zA-Z0-9\u{200c}\u{200d}\u{ad}\u{e9}\u{4e2d}]{1,8}".prop_map(|s| (s.clone(), s)),
        space().prop_map(|s| (s, " ".to_owned())),
        dropped().prop_map(|s| (s, String::new())),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn a_line_shows_its_text_and_nothing_that_hides_or_reorders_it(
        pieces in prop::collection::vec(piece(), 0..=24),
    ) {
        let (written, shown): (Vec<String>, Vec<String>) = pieces.into_iter().unzip();
        let shown = shown.concat();
        let shown: Vec<&str> = shown.split(' ').filter(|w| !w.is_empty()).collect();
        prop_assert_eq!(line(&written.concat()), shown.join(" "));
    }

    #[test]
    fn a_line_of_any_text_is_plain_and_already_a_line(input in any::<String>(), noise in dropped()) {
        let once = line(&format!("{input}{noise}{input}"));
        prop_assert!(!once.chars().any(hides), "a hidden character survived in {once:?}");
        prop_assert!(!once.contains("  "), "uncollapsed spaces in {once:?}");
        prop_assert_eq!(once.trim(), once.as_str());
        prop_assert_eq!(line(&once), once);
    }
}
