use proptest::prelude::*;

use super::reply;

fn html_fragment() -> impl Strategy<Value = String> {
    let token = prop_oneof![
        Just("<html>".to_owned()),
        Just("</html>".to_owned()),
        Just("<!DOCTYPE html>".to_owned()),
        Just("<!--".to_owned()),
        Just("-->".to_owned()),
        Just("<!--!>".to_owned()),
        Just("HTTP/1.1 502 Bad Gateway\r\n".to_owned()),
        Just("502 Bad Gateway\n".to_owned()),
        Just("Content-Type: text/html\r\n\r\n".to_owned()),
        Just("\n".to_owned()),
        Just("\r\n".to_owned()),
        Just("\u{feff}".to_owned()),
        Just("<script>".to_owned()),
        Just("</script>".to_owned()),
        Just("hello world".to_owned()),
        "\\PC{0,16}",
    ];
    prop::collection::vec(token, 0..=24).prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn arbitrary_utf8_and_html_never_panic(input in html_fragment()) {
        if let Some(out) = reply(&input) {
            prop_assert!(out.len() <= input.len().saturating_add(16));
        }
    }

    #[test]
    fn inputs_without_angle_bracket_are_untouched(input in "[^<]{0,128}") {
        prop_assert_eq!(reply(&input), None);
    }

    #[test]
    fn standalone_proxy_page_is_stripped(
        prefix in "[a-zA-Z0-9 ]{0,24}",
        body in "[a-zA-Z0-9 ]{0,32}",
        suffix in "[a-zA-Z0-9 ]{0,24}",
        use_doctype in any::<bool>(),
    ) {
        let open = if use_doctype { "<!doctype html><html>" } else { "<html>" };
        let marker = "PROXY_ERR_SENTINEL";
        let page = format!("{open}<body>{marker} {body}</body></html>");
        let full = if prefix.is_empty() && suffix.is_empty() {
            page
        } else if prefix.is_empty() {
            format!("{page}\n{suffix}")
        } else if suffix.is_empty() {
            format!("{prefix}\n{page}")
        } else {
            format!("{prefix}\n{page}\n{suffix}")
        };
        let cleaned = reply(&full);
        prop_assert!(cleaned.is_some(), "expected standalone proxy page to be stripped: {full:?}");
        if let Some(out) = cleaned {
            prop_assert!(!out.contains(marker), "proxy page leaked into output: {out:?}");
        }
    }
}
