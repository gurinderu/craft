#![no_main]

//! What is left of a text a terminal would be shown: nothing that hides in any text, and, of one
//! put together here from words and sequences that show nothing, the words alone.

use libfuzzer_sys::fuzz_target;
use std::sync::LazyLock;

/// A control, or a character that reorders or hides what a terminal shows.
fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// What begins a control string: a title, a hyperlink, a device's or an application's own.
const STRINGS: [&str; 10] = [
    "\u{1b}]", "\u{1b}P", "\u{1b}X", "\u{1b}^", "\u{1b}_", "\u{9d}", "\u{90}", "\u{98}", "\u{9e}",
    "\u{9f}",
];
const STRING_ENDS: [&str; 3] = ["\u{7}", "\u{1b}\\", "\u{9c}"];
const CONTROL_SEQUENCES: [&str; 2] = ["\u{1b}[", "\u{9b}"];
const SHORT_ESCAPES: [&str; 11] = [
    "\u{1b}7",
    "\u{1b}8",
    "\u{1b}=",
    "\u{1b}>",
    "\u{1b}c",
    "\u{1b}M",
    "\u{1b}(B",
    "\u{1b})0",
    "\u{1b}#8",
    "\u{1b} F",
    "\u{1b}$(B",
];
const SPACES: [&str; 11] = [
    " ", "  ", "\n", "\r\n", "\t", "\u{b}", "\u{c}", "\u{85}", "\u{a0}", "\u{2028}", "\u{3000}",
];

/// Each character that hides and, alone, neither begins a sequence nor reads as a space.
static ALONE: LazyLock<Vec<char>> = LazyLock::new(|| {
    let begins = |c| {
        STRINGS
            .iter()
            .chain(&CONTROL_SEQUENCES)
            .any(|s| s.starts_with(c))
    };
    ('\0'..='\u{e007f}')
        .filter(|c| hides(*c) && !c.is_whitespace() && !begins(*c))
        .collect()
});

/// Choices that follow from the input: the same text makes the same ones.
struct Picks(u64);

impl Picks {
    fn of(text: &str) -> Self {
        Self(
            text.bytes()
                .fold(0, |sum, b| sum.wrapping_mul(31).wrapping_add(u64::from(b))),
        )
    }

    fn below(&mut self, end: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % end
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

/// A control sequence up to its final character, `word`'s digits and signs its parameters.
fn open_sequence(picks: &mut Picks, word: &str) -> String {
    let parameters = word.chars().filter(|c| ('0'..='?').contains(c));
    let between = picks.one(&["", "", " ", "!"]);
    picks
        .one(&CONTROL_SEQUENCES)
        .chars()
        .chain(parameters)
        .chain(between.chars())
        .collect()
}

fn whole_sequence(picks: &mut Picks, word: &str) -> String {
    let last = char::from(b'@' + picks.below(63) as u8);
    format!("{}{last}", open_sequence(picks, word))
}

/// A control string that carries `word`, up to its terminator.
fn open_string(picks: &mut Picks, word: &str) -> String {
    format!("{}{word}", picks.one(&STRINGS))
}

/// What a terminal shows nothing of, and which takes nothing of what follows it.
fn silent(picks: &mut Picks, word: &str) -> String {
    match picks.below(5) {
        0 => whole_sequence(picks, word),
        1 => open_string(picks, word) + picks.one(&STRING_ENDS),
        // An ESC that begins another escape ends the string as well, another string among them.
        2 => {
            let cut = (0..=picks.below(3)).map(|_| open_string(picks, word));
            cut.collect::<String>() + "\u{1b}[1m"
        }
        3 => picks.one(&SHORT_ESCAPES).to_owned(),
        _ => picks.one(&ALONE).to_string(),
    }
}

/// What parts two words: a space of some kind, or the end of the line a sequence was left open on.
fn gap(picks: &mut Picks, word: &str) -> String {
    match picks.below(4) {
        0 => open_sequence(picks, word) + picks.one(&["\n", "\r"]),
        1 => open_string(picks, word) + picks.one(&["\n", "\r"]),
        _ => picks.one(&SPACES).to_owned(),
    }
}

/// The words of `text` come through whole and alone, whatever shows nothing is put within and
/// between them.
fn shows_words_alone(text: &str) {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| word.chars().filter(|c| !hides(*c)).collect())
        .filter(|word: &String| !word.is_empty())
        .collect();
    let mut picks = Picks::of(text);
    let mut written = String::new();
    for word in &words {
        let carried: String = word.chars().take(12).collect();
        let at = picks.below(word.chars().count() + 1);
        written.extend(word.chars().take(at));
        written += &silent(&mut picks, &carried);
        written.extend(word.chars().skip(at));
        written += &gap(&mut picks, &carried);
    }
    // The text may end before a sequence does.
    written += &match picks.below(3) {
        0 => open_sequence(&mut picks, "1;2"),
        1 => open_string(&mut picks, "title"),
        _ => "\u{1b}".to_owned(),
    };
    assert_eq!(
        craft_store::plain::line(&written),
        words.join(" "),
        "{written:?}"
    );
}

fuzz_target!(|text: &str| {
    let once = craft_store::plain::line(text);
    assert!(!once.chars().any(hides), "{once:?}");
    assert!(!once.contains("  ") && once.trim() == once, "{once:?}");
    assert_eq!(craft_store::plain::line(&once), once);
    // Plain ASCII words come through whole.
    let words: Vec<&str> = text.split_ascii_whitespace().collect();
    if text
        .chars()
        .all(|c| c.is_ascii_graphic() || c == ' ' || c == '\n')
    {
        assert_eq!(once, words.join(" "));
    }
    shows_words_alone(text);
});
