use serde_json::{Value, json};

use super::{Recovered, mark, marked, read, unmarked, with_mark};

/// Every cause a recovery names, by `craft <kind> unfinished --cause`'s names.
pub(super) const CAUSES: [&str; 6] = ["start", "limit", "harness", "host", "step", "rounds"];

fn pretty(v: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(v).unwrap())
}

#[test]
fn the_mark_comes_off_where_it_stands_and_nothing_else_does() {
    let plain = pretty(&json!({"a": {"recoveredStop": true}, "b": 1}));
    assert_eq!(
        unmarked(plain.as_bytes()),
        plain.as_bytes(),
        "a nested one stays"
    );
    let last = plain.replace("  \"b\": 1\n}", "  \"b\": 1,\n  \"recoveredStop\": true\n}");
    assert_eq!(unmarked(last.as_bytes()), plain.as_bytes(), "{last}");
    let mid = plain.replace("  \"b\": 1", "  \"recoveredStop\": true,\n  \"b\": 1");
    assert_eq!(unmarked(mid.as_bytes()), plain.as_bytes(), "{mid}");
    assert_eq!(unmarked(b"\xff"), &b"\xff"[..]);
}

#[test]
fn only_a_state_whose_mark_is_set_is_marked() {
    let d = tempfile::tempdir().unwrap();
    assert!(!marked(d.path()), "no state");
    let state = d.path().join("state.json");
    for (text, set) in [
        (r#"{"version": 1}"#, false),
        (r#"{"version": 1, "recoveredStop": false}"#, false),
        (r#"{"version": 1, "recoveredStop": true}"#, true),
        (r#"{"version": 1, "recoveredStop": "limit"}"#, true),
        (r#"{"version": 1, "recoveredStop": 3}"#, false),
        ("{", false),
    ] {
        std::fs::write(&state, text).unwrap();
        assert_eq!(marked(d.path()), set, "{text}");
    }
}

/// States as a kind saves them, in shapes an older binary may have left: members missing, out of
/// order, nested objects and strings that look like the mark.
fn saved() -> Vec<String> {
    let states = [
        json!({"version": 1}),
        json!({"version": 4, "cwd": "/r", "args": {"craftVersion": "0.1"}, "phase": "lens"}),
        json!({"phase": "validate", "version": 1, "tasks": [], "seen": {}}),
        json!({"version": 1, "notes": ["\n  \"recoveredStop\": true,"], "x": {"recoveredStop": true}}),
        json!({"version": 1, "tasks": [{"id": "t1", "deps": [1, 2]}], "stopped": null}),
    ];
    let mut out: Vec<String> = states.iter().map(pretty).collect();
    out.extend(
        states
            .iter()
            .map(|v| serde_json::to_string_pretty(v).unwrap()),
    );
    // In a struct's order, as a kind writes it, not sorted as a parsed object prints.
    out.push(
        "{\n  \"version\": 4,\n  \"cwd\": \"/r\",\n  \"args\": {\n    \"x\": 1\n  }\n}\n".into(),
    );
    out
}

#[test]
fn the_mark_set_on_any_saved_state_comes_off_to_its_very_bytes() {
    for state in saved() {
        for cause in CAUSES {
            let set = with_mark(state.as_bytes(), cause).unwrap();
            let back: Value = serde_json::from_slice(&set).unwrap();
            assert_eq!(back["recoveredStop"], json!(cause), "{state}");
            assert_eq!(unmarked(&set), state.as_bytes(), "{cause}: {state}");
            assert_eq!(
                with_mark(&set, cause).unwrap(),
                set,
                "a state marked for the same cause is left as it is"
            );
            for other in CAUSES.iter().filter(|c| **c != cause) {
                let renamed = with_mark(&set, other).unwrap();
                let back: Value = serde_json::from_slice(&renamed).unwrap();
                assert_eq!(back["recoveredStop"], json!(other), "{cause} → {other}");
                assert_eq!(unmarked(&renamed), state.as_bytes(), "{cause} → {other}");
            }
        }
    }
}

#[test]
fn a_mark_set_before_marks_named_a_cause_is_named_by_the_next_recovery() {
    for state in saved() {
        let Some(body) = state.trim_end().strip_suffix("\n}") else {
            continue;
        };
        let tail = if state.ends_with('\n') { "\n" } else { "" };
        let flagged = format!("{body},\n  \"recoveredStop\": true\n}}{tail}");
        let named = with_mark(flagged.as_bytes(), "host").unwrap();
        let back: Value = serde_json::from_slice(&named).unwrap();
        assert_eq!(back["recoveredStop"], json!("host"), "{state}");
        assert_eq!(unmarked(&named), state.as_bytes(), "{state}");
    }
    // A mark that cannot be taken off where it stands is not doubled.
    let compact = br#"{"version": 1, "recoveredStop": true}"#;
    assert_eq!(
        with_mark(compact, "host"),
        Err("its mark for another cause cannot be taken off where it stands")
    );
}

#[test]
fn a_state_no_kind_saved_is_not_marked() {
    for text in [
        "{",
        "[1]",
        "{}",
        "{\"version\": 1}",
        "\u{ff}",
        "{\n  \"recoveredStop\": false\n}\n",
    ] {
        assert!(with_mark(text.as_bytes(), "step").is_err(), "{text:?}");
    }
}

#[test]
fn the_mark_is_written_whole_into_the_state_as_it_stands() {
    let d = tempfile::tempdir().unwrap();
    mark(d.path(), "limit").expect("no state: nothing to mark");
    assert!(!d.path().join("state.json").exists(), "none written");
    let state = d.path().join("state.json");
    let before = saved().remove(1);
    std::fs::write(&state, &before).unwrap();
    mark(d.path(), "limit").unwrap();
    assert_eq!(read(d.path()), Some(Recovered::Cause("limit".into())));
    assert!(!d.path().join("state.json.tmp").exists());
    let set = std::fs::read(&state).unwrap();
    assert_eq!(unmarked(&set), before.as_bytes());
    mark(d.path(), "limit").unwrap();
    assert_eq!(std::fs::read(&state).unwrap(), set, "marked once");
    mark(d.path(), "harness").unwrap();
    assert_eq!(
        read(d.path()),
        Some(Recovered::Cause("harness".into())),
        "the latest recovery's cause"
    );
    assert_eq!(unmarked(&std::fs::read(&state).unwrap()), before.as_bytes());
    std::fs::write(&state, "{").unwrap();
    assert!(mark(d.path(), "step").is_err());
    assert_eq!(std::fs::read(&state).unwrap(), b"{", "left as it was");
}

#[test]
fn a_state_that_cannot_be_read_is_said_not_passed_over() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("state.json")).unwrap();
    let e = mark(d.path(), "step").unwrap_err();
    assert!(matches!(e, super::MarkError::Unreadable { .. }), "{e}");
}

mod named;
