#![no_main]

use libfuzzer_sys::fuzz_target;

/// A control, or a character that reorders or hides what a terminal shows.
fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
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
});
