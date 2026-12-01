//! What the matcher keeps of JavaScript's semantics where its output depends on them: `Date.parse` (NaN for no time),
//! `slice` in UTF-16 code units, `toFixed(3)` and `String(n)`.

use craft_store::js::{JsString, number_text};

/// `Date.parse(text)`: milliseconds since the epoch, NaN when it names no time.
pub fn date_ms(text: &str) -> f64 {
    craft_store::cost::date::parse_ms(text).unwrap_or(f64::NAN)
}

/// A run-store timestamp (`2026-10-21T19-12-00Z`) as epoch ms.
pub fn run_time(ts: &str) -> f64 {
    let colons = ts
        .strip_suffix('Z')
        .and_then(|t| t.rsplit_once('T'))
        .filter(|(_, time)| {
            time.len() == 8
                && time.as_bytes().get(2) == Some(&b'-')
                && time.as_bytes().get(5) == Some(&b'-')
        })
        .map(|(date, time)| format!("{date}T{}Z", time.replace('-', ":")));
    date_ms(colons.as_deref().unwrap_or(ts))
}

/// `s.slice(0, n)`: at most `n` UTF-16 code units, a pair cut in two read as U+FFFD, as a terminal shows it.
pub fn slice16(s: &str, n: usize) -> String {
    JsString::from_utf16(s.encode_utf16().take(n).collect()).to_utf8_lossy()
}

/// `slice16` kept in JavaScript's string domain, for the JSON text, which writes a cut pair as `\udXXX`.
pub fn slice16_js(s: &str, n: usize) -> JsString {
    JsString::from_utf16(s.encode_utf16().take(n).collect())
}

/// `x.toFixed(3)` for a number in [0, 1]: its exact value rounded to three places, a tie to the larger.
pub fn to_fixed3(x: f64) -> String {
    // Rust's precision formatting writes the exact binary value, digit for digit, past where a tie could hide.
    let exact = format!("{x:.1100}");
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let (head, rest) = frac.split_at(frac.len().min(3));
    let mut n: u64 = format!("{int}{head}").parse().unwrap_or(0);
    if rest.as_bytes().first().is_some_and(|d| *d >= b'5') {
        n += 1;
    }
    format!("{}.{:03}", n / 1000, n % 1000)
}

/// `Number(x.toFixed(3))`.
pub fn round3(x: f64) -> f64 {
    to_fixed3(x).parse().unwrap_or(x)
}

/// `v == null || v === '' ? '-' : String(v)` of a text.
pub fn dash(v: Option<&str>) -> String {
    v.filter(|s| !s.is_empty())
        .map_or_else(|| "-".to_owned(), str::to_owned)
}

/// The same of a number.
pub fn dash_num(v: Option<f64>) -> String {
    v.map_or_else(|| "-".to_owned(), number_text)
}

/// `s` safe to print on a terminal: each control character (C0, DEL, C1), line or paragraph separator and
/// bidirectional formatting character escaped as Rust writes it (`\n`, `\u{1b}`), every other character as it is.
pub fn shown(s: &str) -> String {
    let unsafe_char = |c: char| {
        c.is_control()
            || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if unsafe_char(c) {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{date_ms, round3, run_time, shown, slice16, to_fixed3};

    #[test]
    fn shown_text_escapes_what_a_terminal_would_act_on_and_keeps_the_rest() {
        assert_eq!(
            shown("a\u{1b}[2Jb\tc\r\nd\u{7f}\u{9b}"),
            "a\\u{1b}[2Jb\\tc\\r\\nd\\u{7f}\\u{9b}"
        );
        for c in [
            '\u{061c}', '\u{200e}', '\u{200f}', '\u{2028}', '\u{2029}', '\u{202a}', '\u{202e}',
            '\u{2066}', '\u{2069}',
        ] {
            assert_eq!(
                shown(&c.to_string()),
                c.escape_default().to_string(),
                "{c:?}"
            );
        }
        assert_eq!(
            shown("é 😀 \\ ` ' \" \u{2027} \u{202f} \u{2065} \u{206a}"),
            "é 😀 \\ ` ' \" \u{2027} \u{202f} \u{2065} \u{206a}"
        );
    }

    #[test]
    fn to_fixed_rounds_the_exact_value_and_a_tie_up() {
        assert_eq!(to_fixed3(0.0625), "0.063");
        assert_eq!(to_fixed3(1.0 / 3.0), "0.333");
        assert_eq!(to_fixed3(2.0 / 3.0), "0.667");
        assert_eq!(to_fixed3(0.0), "0.000");
        assert_eq!(to_fixed3(1.0), "1.000");
        // As Node prints them: 0.9995 and 0.0005 are a little over in binary, 0.1235 and 0.0045 a little under.
        assert_eq!(to_fixed3(0.9995), "1.000");
        assert_eq!(to_fixed3(0.0005), "0.001");
        assert_eq!(to_fixed3(0.1235), "0.123");
        assert_eq!(to_fixed3(0.0045), "0.004");
        assert_eq!(to_fixed3(3.0 / 16.0), "0.188");
        assert!((round3(0.123_456) - 0.123).abs() < f64::EPSILON);
    }

    #[test]
    fn a_run_stamp_and_an_iso_time_read_as_the_same_instant() {
        assert!((run_time("2026-10-21T19-12-00Z") - date_ms("2026-10-21T19:12:00Z")).abs() < 1.0);
        assert!(!date_ms("2026-10-21T19:12:00Z").is_nan());
        assert!(date_ms("nope").is_nan());
        assert!(run_time("nope").is_nan());
    }

    #[test]
    fn a_slice_counts_utf16_units() {
        assert_eq!(slice16("abc", 2), "ab");
        assert_eq!(slice16("a😀b", 2), "a\u{FFFD}");
        assert_eq!(slice16("a😀b", 3), "a😀");
    }
}
