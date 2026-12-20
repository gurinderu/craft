use proptest::prelude::*;

use super::line;

fn adversarial_text() -> impl Strategy<Value = String> {
    let chunk = prop_oneof![
        Just("\x1b[31m".to_owned()),
        Just("\x1b[0m".to_owned()),
        Just("\x1b]0;title\x07".to_owned()),
        Just("\x1b]8;;https://example.com\x1b\\".to_owned()),
        Just("\u{9b}31m".to_owned()),
        Just("\u{9d}osc\u{9c}".to_owned()),
        Just("\u{202e}".to_owned()),
        Just("\u{200b}".to_owned()),
        Just("\u{feff}".to_owned()),
        Just("\r\n\t ".to_owned()),
        Just("\u{0000}\u{0007}\u{007f}".to_owned()),
        Just("\u{00a0}".to_owned()),
        "\\PC{0,16}",
    ];
    prop::collection::vec(chunk, 0..=20).prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn plain_line_strips_controls_and_is_idempotent(input in adversarial_text()) {
        let once = line(&input);
        prop_assert!(
            once.chars().all(|c| !c.is_control()),
            "control char survived in {once:?} from {input:?}"
        );
        prop_assert!(!once.contains("  "), "uncollapsed spaces in {once:?}");
        prop_assert_eq!(once.trim(), once.as_str());
        let twice = line(&once);
        prop_assert_eq!(twice, once);
    }

    #[test]
    fn plain_line_arbitrary_unicode_never_panics_and_is_idempotent(input in any::<String>()) {
        let once = line(&input);
        prop_assert!(once.chars().all(|c| !c.is_control()));
        prop_assert_eq!(line(&once), once);
    }
}
