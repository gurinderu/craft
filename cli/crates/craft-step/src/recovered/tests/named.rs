//! A mark names the cause its recovery filed the stop for, or — set before marks named one — none;
//! either comes off whole, and a kind saves it as it read it.

use serde_json::json;

use super::super::{Recovered, read, unmarked, unset};
use super::CAUSES;

#[test]
fn a_mark_named_by_a_cause_or_set_before_marks_named_one_comes_off_whole() {
    let plain = "{\n  \"version\": 1,\n  \"b\": [\n    1,\n    2\n  ]\n}\n".to_owned();
    for (mark, cause) in CAUSES
        .iter()
        .map(|c| (json!(c), Some(*c)))
        .chain([(json!(true), None)])
    {
        let last = plain.replace(
            "\n  ]\n}",
            &format!("\n  ],\n  \"recoveredStop\": {mark}\n}}"),
        );
        let mid = plain.replace(
            "  \"version\": 1,",
            &format!("  \"recoveredStop\": {mark},\n  \"version\": 1,"),
        );
        for set in [&last, &mid] {
            assert_ne!(set, &plain, "{mark}");
            assert_eq!(unmarked(set.as_bytes()), plain.as_bytes(), "{set}");
            let d = tempfile::tempdir().unwrap();
            std::fs::write(d.path().join("state.json"), set).unwrap();
            let got = read(d.path()).expect("marked");
            assert_eq!(got.cause(), cause, "{set}");
        }
    }
    let last = plain.replace("\n  ]\n}", "\n  ],\n  \"recoveredStop\": false\n}");
    let mid = plain.replace(
        "  \"version\": 1,",
        "  \"recoveredStop\": false,\n  \"version\": 1,",
    );
    for no_mark in [last, mid] {
        assert_eq!(
            unmarked(no_mark.as_bytes()),
            no_mark.as_bytes(),
            "{no_mark}"
        );
    }
}

#[test]
fn a_kind_leaves_out_only_a_field_that_holds_no_mark() {
    assert!(unset(&None));
    assert!(unset(&Some(Recovered::Flag(false))));
    assert!(!unset(&Some(Recovered::Flag(true))));
    assert!(!unset(&Some(Recovered::Cause("limit".into()))));
    for (text, back) in [
        ("true", Recovered::Flag(true)),
        ("\"limit\"", Recovered::Cause("limit".into())),
    ] {
        let read: Recovered = serde_json::from_str(text).unwrap();
        assert_eq!(read, back);
        assert_eq!(serde_json::to_string(&read).unwrap(), text, "saved as read");
    }
}
