use std::path::Path;

use super::unescape;
use super::{Literal, literals, test_only};
use crate::scratch::{dir, put};

#[test]
fn only_a_test_build_compiles_what_cfg_test_or_cfg_all_with_test_stands_on() {
    for attr in [
        "#[cfg(test)]",
        "#[ cfg( test ) ]",
        "#![cfg(test)]",
        "#[cfg(all(test, target_os = \"linux\"))]",
        "#[cfg(all(unix, test))]",
        "#[cfg(all(any(unix, windows), test))]",
    ] {
        assert!(test_only(attr), "{attr}");
    }
    for attr in [
        "#[cfg(not(test))]",
        "#[cfg(any(debug_assertions, test))]",
        "#[cfg(unix)]",
        "#[test]",
        "#[cfg(all(unix, tests))]",
        "#[cfg(all(unix, any(windows, test, miri)))]",
        "#[cfg(all(unix, not(any(windows, test, miri))))]",
        "#[cfg_attr(test, allow(dead_code))]",
    ] {
        assert!(!test_only(attr), "{attr}");
    }
}

fn texts(root: &Path) -> Vec<(String, String)> {
    let found = literals(root).unwrap();
    found
        .into_iter()
        .map(|Literal { file, text }| (file, text))
        .collect()
}

/// A crate of each kind of test code beside one shipped string, under both roots.
fn checkout() -> tempfile::TempDir {
    let d = dir();
    let p = d.path();
    put(
        p,
        "cli/bin/craft/src/main.rs",
        "mod run;\n#[cfg(test)]\nmod tests;\n// \"skills/in-a-comment\"\nfn main() { let _ = \"skills/shipped\"; }\n",
    );
    put(
        p,
        "cli/bin/craft/src/tests.rs",
        "const A: &str = \"skills/test-file\";\nmod deeper;\n#[path = \"elsewhere.rs\"]\nmod far;\n",
    );
    put(
        p,
        "cli/bin/craft/src/elsewhere.rs",
        "const A: &str = \"skills/test-far\";\n",
    );
    put(
        p,
        "cli/bin/craft/src/tests/deeper.rs",
        "const A: &str = \"skills/test-child\";\n",
    );
    put(
        p,
        "cli/bin/craft/src/run.rs",
        "#[cfg(test)]\n#[path = \"run_tests.rs\"]\nmod tests;\n#[cfg(all(test, unix))]\nfn t() { \"skills/test-fn\"; }\n#[cfg(test)]\n/// A doc line between the attribute and its item.\n// and a comment\nfn d() { \"skills/after-doc\"; }\n#[cfg(test)]\nmod inline { const B: &str = r\"skills/inline\"; }\npub fn f() -> String { format!(\"skills/{}/the rust-review skill\", 1) }\n",
    );
    put(
        p,
        "cli/bin/craft/src/run_tests.rs",
        "const A: &str = \"skills/path-test\";\n",
    );
    put(
        p,
        "cli/crates/one/src/lib.rs",
        "pub const R: &str = \"skills/review-rules\";\nmod kept;\nmod a {\n    #[cfg(test)]\n    mod kept;\n}\n",
    );
    // Not the inline module's test file, which would be a/kept.rs: a production module of its own name.
    put(
        p,
        "cli/crates/one/src/kept.rs",
        "pub const K: &str = \"Load the rust-review Skill.\";\n",
    );
    put(
        p,
        "cli/crates/one/src/gated.rs",
        "#![cfg(test)]\nconst A: &str = \"skills/inner-attr\";\n",
    );
    put(
        p,
        "cli/crates/one/tests/it.rs",
        "const A: &str = \"skills/integration\";\n",
    );
    d
}

#[test]
fn the_strings_are_the_non_test_code_of_each_crate_and_no_test_code_or_comment() {
    let d = checkout();
    assert_eq!(
        texts(d.path()),
        [
            (
                "cli/bin/craft/src/main.rs".to_owned(),
                "skills/shipped".to_owned()
            ),
            (
                "cli/bin/craft/src/run.rs".to_owned(),
                "skills/{}/the rust-review skill".to_owned()
            ),
            (
                "cli/crates/one/src/kept.rs".to_owned(),
                "Load the rust-review Skill.".to_owned()
            ),
            (
                "cli/crates/one/src/lib.rs".to_owned(),
                "skills/review-rules".to_owned()
            ),
        ]
    );
}

#[test]
fn unescape_decodes_rust_escapes_continuations_and_raw_strings() {
    assert_eq!(
        unescape::quoted("\"load the rust-ml \\\n    skill\""),
        "load the rust-ml skill"
    );
    assert_eq!(
        unescape::quoted("\"load the rust-ml \\\r\n\t \n  skill\""),
        "load the rust-ml skill"
    );
    // Rust Reference STRING_CONTINUE skips only space, tab, LF and CR — never form feed (\x0C).
    assert_eq!(unescape::quoted("\"a\\\n\x0Cb\""), "a\x0Cb");
    assert_eq!(
        unescape::quoted(r#""\n\r\t\\\0\'\" \x60\x73\u{60}\u{00_60}\u{000060}""#),
        "\n\r\t\\\0'\" `s```"
    );
    assert_eq!(unescape::raw(r#"r"skills/rust-web""#), "skills/rust-web");
    assert_eq!(
        unescape::raw("r#\"see \"skills/rust-cli\"\"#"),
        r#"see "skills/rust-cli""#
    );
    assert_eq!(unescape::raw("r##\"plain\"##"), "plain");
}

#[test]
fn unescape_preserves_malformed_escapes_without_panicking() {
    for (input, want) in [
        (r#""\x""#, r"\x"),
        (r#""\x6""#, r"\x6"),
        (r#""\xZZ""#, r"\xZZ"),
        (r#""\uX""#, r"\uX"),
        (r#""\u{}""#, r"\u{}"),
        (r#""\u{60""#, r"\u{60"),
        (r#""\u{0000060}""#, r"\u{0000060}"),
        (r#""\u{D800}""#, r"\u{D800}"),
        (r#""\z""#, r"\z"),
        ("\"a\\\rX\"", "a\\\rX"),
        ("\"\\", "\"\\"),
        ("\"a\\\"", "a\\"),
    ] {
        assert_eq!(unescape::quoted(input), want, "{input}");
    }
    assert_eq!(unescape::raw("r\""), "r\"");
}

#[test]
fn escaped_multiline_and_raw_strings_are_decoded_and_non_matching_literals_ignored() {
    let d = dir();
    let p = d.path();
    // File has no bare `skill`, backtick, or `craft:` in raw source — only decoded forms match.
    put(
        p,
        "cli/bin/craft/src/main.rs",
        concat!(
            "pub const CONT: &str = \"load the rust-ml \\\n    skill\";\n",
            "pub const HEX: &str = \"see \\x60specs\\x60\";\n",
            "pub const UNI: &str = \"see \\u{60}rust-web\\u{60}\";\n",
            "pub const QUOTED: &str = \"say \\\"the rust-cli skill\\\"\";\n",
            "pub const PLAIN: &str = \"nothing interesting here\";\n",
        ),
    );
    put(
        p,
        "cli/crates/one/src/lib.rs",
        concat!(
            "pub const RAW: &str = r#\"load `rust-ml` from skills/rust-ml\"#;\n",
            "pub const OTHER: &str = r\"just text\";\n",
        ),
    );
    assert_eq!(
        texts(p),
        [
            (
                "cli/bin/craft/src/main.rs".to_owned(),
                "load the rust-ml skill".to_owned()
            ),
            (
                "cli/bin/craft/src/main.rs".to_owned(),
                "see `specs`".to_owned()
            ),
            (
                "cli/bin/craft/src/main.rs".to_owned(),
                "see `rust-web`".to_owned()
            ),
            (
                "cli/bin/craft/src/main.rs".to_owned(),
                "say \"the rust-cli skill\"".to_owned()
            ),
            (
                "cli/crates/one/src/lib.rs".to_owned(),
                "load `rust-ml` from skills/rust-ml".to_owned()
            ),
        ]
    );
}

#[test]
fn a_root_that_is_gone_or_holds_no_crate_is_a_misconfiguration_not_a_pass() {
    let d = dir();
    put(d.path(), "cli/bin/craft/src/main.rs", "fn main() {}\n");
    let gone = literals(d.path()).unwrap_err();
    assert!(gone.starts_with("cli/crates/: cannot be read: "), "{gone}");
    put(d.path(), "cli/crates/empty/Cargo.toml", "");
    assert_eq!(
        literals(d.path()).unwrap_err(),
        "cli/crates/: no crate sources found — nothing was checked (this is a misconfiguration, not a pass)"
    );
}

#[test]
fn the_checkouts_strings_hold_the_review_rules_directory_and_no_test_file() {
    let found = literals(&crate::root()).unwrap();
    assert!(
        found
            .iter()
            .any(|l| l.file == "cli/crates/craft-review/src/prompts.rs"
                && l.text == "skills/review-rules"),
        "{found:?}"
    );
    let tests: Vec<&Literal> = found
        .iter()
        .filter(|l| {
            l.file.ends_with("_tests.rs")
                || l.file.contains("/tests/")
                || l.file.ends_with("/tests.rs")
        })
        .collect();
    assert!(tests.is_empty(), "{tests:?}");
}
