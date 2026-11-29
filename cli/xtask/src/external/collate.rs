//! `a.localeCompare(b)` as Node's ICU sorts printable ASCII under its default (`en-US`, punctuation not ignored):
//! every character weighed at the primary level in this order, letters without case; then case, lower first. A
//! character outside printable ASCII is weighed after all of them by its code point — the COUNTS keys the matcher
//! sorts are PR numbers, `ALL`, severity words and bucket names.

use std::cmp::Ordering;

/// Printable ASCII in ICU's primary order, a letter's two cases as one.
const ORDER: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789abcdefghijklmnopqrstuvwxyz";

fn primary(c: char) -> u32 {
    let lower = c.to_ascii_lowercase();
    ORDER
        .find(lower)
        .and_then(|i| u32::try_from(i).ok())
        .unwrap_or(0x100 + u32::from(c))
}

/// The order `localeCompare` gives `a` and `b`.
pub fn compare(a: &str, b: &str) -> Ordering {
    let weights = |s: &str| s.chars().map(primary).collect::<Vec<_>>();
    let case = |s: &str| {
        s.chars()
            .map(|c| c.is_ascii_uppercase())
            .collect::<Vec<_>>()
    };
    weights(a)
        .cmp(&weights(b))
        .then_with(|| case(a).cmp(&case(b)))
        .then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::compare;

    /// Strings of the characters the COUNTS keys hold, sorted here and by Node's own `localeCompare`.
    #[test]
    fn the_order_is_nodes_locale_compare() {
        let alphabet: Vec<char> = "7ALl|-()_ isS0a1Z".chars().collect();
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut words: Vec<String> = Vec::new();
        for _ in 0..400 {
            let mut w = String::new();
            for _ in 0..=(seed % 6) {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let at = usize::try_from(seed % alphabet.len() as u64).unwrap();
                w.push(alphabet[at]);
            }
            words.push(w);
        }
        words.extend(
            [
                "7|must-fix|SEEN_CONFIRMED",
                "ALL|must-fix|SEEN_CONFIRMED",
                "ALL|important(should-fix)|UNCLEAR",
                "12|null|SEEN_WEAK",
            ]
            .map(str::to_owned),
        );
        let node = crate::scratch::node(
            "integrations/shared/json-object.mjs",
            "return [...words].sort((a, b) => a.localeCompare(b))",
            &serde_json::json!(words),
        );
        let mut ours = words.clone();
        ours.sort_by(|a, b| compare(a, b));
        assert_eq!(serde_json::json!(ours), node);
    }
}
