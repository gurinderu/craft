//! The `en-US` collation used by the matcher's COUNTS table.

use std::cmp::Ordering;
use std::sync::LazyLock;

use icu_collator::{Collator, CollatorBorrowed, options::CollatorOptions};
use icu_locale_core::locale;

static EN_US: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    #[expect(clippy::expect_used, reason = "en-US uses ICU's compiled-in data")]
    Collator::try_new(locale!("en-US").into(), CollatorOptions::default())
        .expect("compiled-in en-US collation data")
});

/// Canonically equivalent spellings compare equal so the stable sort keeps both in input order.
pub fn compare(a: &str, b: &str) -> Ordering {
    EN_US.compare(a, b)
}

#[cfg(test)]
mod tests {
    use super::compare;

    /// The order of COUNT keys under JavaScript's `localeCompare(b, "en-US")`.
    #[test]
    fn unicode_count_keys_follow_en_us_order() {
        let mut keys = [
            "7|z|X", "7|ä|X", "7|A|X", "7|å|X", "7|a-|X", "7|a_|X", "7|a|X",
        ];
        keys.sort_by(|a, b| compare(a, b));
        assert_eq!(
            keys,
            [
                "7|a_|X", "7|a-|X", "7|a|X", "7|A|X", "7|å|X", "7|ä|X", "7|z|X"
            ]
        );
    }

    #[test]
    fn equivalent_count_keys_keep_either_input_order() {
        let composed = "ALL|é|X";
        let decomposed = "ALL|e\u{301}|X";
        for input in [[composed, decomposed], [decomposed, composed]] {
            let mut keys = input;
            keys.sort_by(|a, b| compare(a, b));
            assert_eq!(keys, input);
        }
    }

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
            "return [...words].sort((a, b) => a.localeCompare(b, 'en-US'))",
            &serde_json::json!(words),
        );
        let mut ours = words.clone();
        ours.sort_by(|a, b| compare(a, b));
        assert_eq!(serde_json::json!(ours), node);
    }
}
