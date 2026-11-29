//! The tables are not remembered: each word is run through the JavaScript that reads it at run time. The `ok` row is
//! pinned by recognition, since `parseVerdict` falls through to `Approve` for any word; the other rows by the token
//! `parseVerdict` returns. Only the table → engine direction, and only OpenCode's engine (node #57's ceiling).

use serde_json::json;

use super::super::tables::{EVIDENCE, OUTCOMES};
use crate::scratch::node;

fn words(key: &str) -> Vec<&'static str> {
    OUTCOMES.iter().find(|(k, _)| *k == key).unwrap().1.to_vec()
}

#[test]
fn the_verdict_words_are_what_the_opencode_parser_reads() {
    const RUN_RECORD: &str = "integrations/opencode/plugin/run-record.mjs";
    let ok = node(
        RUN_RECORD,
        "return [...words, 'banana'].map(w => m.hasVerdictLine(`Verdict: ${w}`))",
        &json!(words("ok")),
    );
    let mut expected = vec![json!(true); words("ok").len()];
    expected.push(json!(false));
    assert_eq!(
        ok,
        json!(expected),
        "each ok word is recognised, an invented one is not"
    );
    for (key, token) in [
        ("concern", "Warning"),
        ("bad", "Block"),
        ("incomplete", "INCOMPLETE (not run)"),
    ] {
        let parsed = node(
            RUN_RECORD,
            "return words.map(w => m.parseVerdict(w))",
            &json!(words(key)),
        );
        assert_eq!(parsed, json!(vec![token; words(key).len()]), "{key}");
    }
    let keys: Vec<&str> = OUTCOMES.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        keys,
        ["ok", "concern", "bad", "incomplete"],
        "every row is run above"
    );
}

#[test]
fn the_rubric_required_evidence_phrase_is_the_marker_the_runtime_reads() {
    let marker = node(
        "integrations/shared/audit-evidence.mjs",
        "return m.EVIDENCE_MARKER",
        &json!([]),
    );
    assert_eq!(EVIDENCE, [("field", ["Evidence:"].as_slice())]);
    assert_eq!(marker, json!(EVIDENCE[0].1[0]));
}
