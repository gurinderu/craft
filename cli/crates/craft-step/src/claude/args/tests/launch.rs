//! The launch options a parent engine or a launcher passes: the optional pass, the parent's name
//! and the launcher's own recall.

use craft_store::js::Js;

use super::super::launch::{read, via};
use super::obj;

#[test]
fn the_optional_pass_is_none_all_or_the_names_joined() {
    for none in [
        "{}",
        r#"{"optional":null}"#,
        r#"{"optional":""}"#,
        r#"{"optional":false}"#,
        r#"{"optional":"false"}"#,
        r#"{"optional":"none"}"#,
    ] {
        assert_eq!(read(&obj(none)).unwrap().optional, "", "{none}");
    }
    for all in [
        r#"{"optional":true}"#,
        r#"{"optional":"true"}"#,
        r#"{"optional":"all"}"#,
    ] {
        assert_eq!(read(&obj(all)).unwrap().optional, "all", "{all}");
    }
    assert_eq!(
        read(&obj(r#"{"optional":["a","rust-b"]}"#))
            .unwrap()
            .optional,
        "a,rust-b"
    );
    assert_eq!(
        read(&obj(r#"{"optional":" a, b "}"#)).unwrap().optional,
        "a, b"
    );
    for bad in ["7", r#"["a",1]"#, r#""a\nb""#, "{}"] {
        assert_eq!(
            read(&obj(&format!(r#"{{"optional":{bad}}}"#))).unwrap_err(),
            format!("optional={bad} is not true, all or a list of lens names")
        );
    }
}

#[test]
fn the_parent_is_an_engine_name_of_at_most_64_word_characters_dots_colons_and_dashes() {
    assert_eq!(via(None).as_deref(), Some(""));
    assert_eq!(via(Some(&Js::Null)).as_deref(), Some(""));
    assert_eq!(
        via(Some(&Js::str("craft:rust-audit.v2_x"))).as_deref(),
        Some("craft:rust-audit.v2_x")
    );
    assert_eq!(
        via(Some(&Js::str(&"a".repeat(64)))).map(|s| s.len()),
        Some(64)
    );
    for bad in [
        Js::str("a".repeat(65)),
        Js::str("rust audit; rm"),
        Js::str("é"),
        Js::Num(1.0),
    ] {
        assert_eq!(via(Some(&bad)), None, "{bad:?}");
    }
    assert_eq!(
        read(&obj(r#"{"_via":"a b"}"#)).unwrap_err(),
        r#"_via="a b" is not an engine name"#
    );
}

#[test]
fn the_launchers_recall_is_a_boolean_and_its_degraded_note_one_line_beside_it() {
    let l = read(&obj(
        r#"{"_recalled":true,"_recallDegraded":"  cut short "}"#,
    ))
    .unwrap();
    assert!(l.recalled);
    assert_eq!(l.recall_degraded, "cut short");
    assert!(!read(&obj(r#"{"_recalled":null}"#)).unwrap().recalled);
    assert_eq!(
        read(&obj(r#"{"_recalled":"yes"}"#)).unwrap_err(),
        r#"_recalled="yes" is not true or false"#
    );
    for bad in [r#""""#, r#"" ""#, r#""a\nb""#, "1"] {
        assert_eq!(
            read(&obj(&format!(
                r#"{{"_recalled":true,"_recallDegraded":{bad}}}"#
            )))
            .unwrap_err(),
            format!("_recallDegraded={bad} is not one non-blank line of text")
        );
    }
    assert_eq!(
        read(&obj(r#"{"_recallDegraded":"cut"}"#)).unwrap_err(),
        "_recallDegraded is taken only beside _recalled=true"
    );
    assert_eq!(
        read(&obj(r#"{"_recallDegraded":null}"#))
            .unwrap()
            .recall_degraded,
        ""
    );
}
